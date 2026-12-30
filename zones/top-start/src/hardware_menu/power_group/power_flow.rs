use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use chrono::Locale;
use corredo::popovers::ControlledValue;
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, NodeValue, Presence, SectionNode,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, SectionTable, dictionary_table,
        },
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::{status_look::StatusLook, themed_text::panel_figures},
};
use sottomano_system_readings::{
    Source,
    battery_power_profiles::upower_battery_state::{
        Battery, BatterySource, ChargeStatus, ChargerLimit, ChargerSupply, ChargerSupplySource,
    },
};
use sottomano_toml_config::{
    Config,
    configured_quantities::ConfiguredPower,
    severity::{Crossing, SeverityLimits},
};
use uom::si::f64::Power;

use super::{
    PowerGroup, PowerIndicatorMessage, PowerInput, charger_connection::ChargerConnection,
    power_profile::power_profile_control::PowerProfileControl,
};

#[derive(Debug, Clone, Copy)]
pub enum LaptopDrawEstimate {
    NotModelled,
    Modelled(Power),
}

pub struct PowerDraw {
    power: Power,
    status: ChargeStatus,
    expected_laptop: LaptopDrawEstimate,
}

impl PowerDraw {
    pub fn battery_draw(battery: &Battery, expected_laptop: LaptopDrawEstimate) -> Self {
        PowerDraw {
            power: battery.power,
            status: battery.status,
            expected_laptop,
        }
    }

    pub fn connection(&self) -> ChargerConnection {
        ChargerConnection::from(self.status)
    }

    fn breakdown_on_battery(&self) -> SectionBody {
        SectionBody {
            caption: Caption::Captioned("On battery".into()),
            content: SectionContent::Table(self.battery_feeds_table()),
        }
    }

    fn battery_feeds_table(&self) -> SectionTable {
        dictionary_table([LabeledValue::new("Laptop", Quantity::power(self.power))])
    }

    fn breakdown_on_ac(&self) -> SectionBody {
        SectionBody {
            caption: Caption::Captioned("Power split".into()),
            content: SectionContent::Table(self.charger_feeds_table()),
        }
    }

    fn charger_feeds_table(&self) -> SectionTable {
        let into_battery = LabeledValue::new("Into battery", Quantity::power(self.power));
        match self.expected_laptop {
            LaptopDrawEstimate::Modelled(laptop) => dictionary_table([
                LabeledValue::new("Laptop (estimated)", Quantity::power(laptop)),
                into_battery,
            ]),
            LaptopDrawEstimate::NotModelled => dictionary_table([into_battery]),
        }
    }

    pub fn flow_label(&self, locale: Locale) -> String {
        match self.connection() {
            ChargerConnection::Charging => Quantity::signed_power(self.power),
            ChargerConnection::PluggedIdle
            | ChargerConnection::Unplugged
            | ChargerConnection::Unreported => Quantity::power(self.power),
        }
        .localized_text(locale)
    }

    pub fn unplugged_state(&self, battery_draw: SeverityLimits<ConfiguredPower>) -> StatusLook {
        if self.status != ChargeStatus::Discharging {
            return StatusLook::default();
        }
        StatusLook {
            severity: Crossing::Above.severity(&self.power, &battery_draw.converted()),
            ..StatusLook::default()
        }
    }
}

fn charger_rating_table(limit: &ChargerLimit) -> SectionTable {
    dictionary_table([
        LabeledValue::new("Rated", Quantity::power(limit.power())),
        LabeledValue::new("Voltage", Quantity::voltage(limit.voltage)),
        LabeledValue::new("Current", Quantity::current(limit.current)),
    ])
}

pub fn charger_supply_section(charger_supply: &ChargerSupply) -> SectionBody {
    match charger_supply {
        ChargerSupply::Online(limit) => SectionBody::from(charger_rating_table(limit)),
        ChargerSupply::NoChargerOnline => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no charger is plugged in".into()),
        },
    }
}

impl From<&PowerDraw> for SectionBody {
    fn from(power_draw: &PowerDraw) -> Self {
        if power_draw.connection().feeds_from_charger() {
            power_draw.breakdown_on_ac()
        } else {
            power_draw.breakdown_on_battery()
        }
    }
}

pub fn power_draw(
    battery: &LatestSourceValue<BatterySource>,
    profile: &PowerProfileControl,
) -> Option<PowerDraw> {
    battery
        .get()
        .map(|battery| PowerDraw::battery_draw(battery, profile.expected_draw()))
}

pub struct PowerFlow {
    pub state: ChildState,
    pub charger: LatestSourceValue<ChargerSupplySource>,
    pub sections: BTreeMap<PowerFlowSection, SectionNode<PowerFlow>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PowerFlowSection {
    PowerSplit,
    ChargerSupply,
}

impl Default for PowerFlow {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            charger: LatestSourceValue::default(),
            sections: BTreeMap::from([
                (
                    PowerFlowSection::PowerSplit,
                    SectionNode::<PowerFlow>::listed(BatterySource::NAME, power_split_section),
                ),
                (
                    PowerFlowSection::ChargerSupply,
                    SectionNode::<PowerFlow>::listed(
                        ChargerSupplySource::NAME,
                        |node, _input, _config, _clock| {
                            node.charger.section(charger_supply_section)
                        },
                    ),
                ),
            ]),
        }
    }
}

fn power_split_section(
    _node: &PowerFlow,
    input: PowerInput<'_>,
    _config: &Config,
    _clock: Clock,
) -> Section {
    input.readings.battery.section(|battery| {
        SectionBody::from(&PowerDraw::battery_draw(
            battery,
            input.readings.profile.expected_draw(),
        ))
    })
}

fn flow_look(input: PowerInput<'_>, config: &Config) -> StatusLook {
    match power_draw(&input.readings.battery, &input.readings.profile) {
        Some(draw) => draw
            .connection()
            .status_look(draw.unplugged_state(config.panel_menus.hardware.power.battery_draw)),
        None => StatusLook::default(),
    }
}

impl Display for PowerFlow {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Power flow")
    }
}

impl Index<PowerFlowSection> for PowerFlow {
    type Output = SectionNode<PowerFlow>;

    fn index(&self, section: PowerFlowSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for PowerFlow {
    type ChildKey = PowerFlowSection;
    type Child = SectionNode<PowerFlow>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = PowerInput<'parent>;
    type Message = PowerIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = PowerFlowSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<PowerGroup> for PowerFlow {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: PowerInput<'_>, _clock: Clock) -> Presence {
        match input.readings.battery.get() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Lightning(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: PowerInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, PowerIndicatorMessage> {
        let look = self
            .state
            .indicator()
            .recovery
            .shown_look(flow_look(input, config), clock);
        match power_draw(&input.readings.battery, &input.readings.profile) {
            Some(draw) if draw.connection().feeds_from_charger() => {
                Phosphor::PlugCharging(Weight::Regular).into()
            }
            Some(_) | None => self.node_glyph(),
        }
        .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value<'node>(
        &'node self,
        input: PowerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, PowerIndicatorMessage> {
        ControlledValue::Uncontrolled(
            NodeValue::from(&input.readings.battery)
                .unlisted_while_missing()
                .view(config, |_battery| {
                    match power_draw(&input.readings.battery, &input.readings.profile) {
                        Some(draw) => panel_figures(
                            &config.theme.font,
                            draw.flow_label(config.calendar.locale),
                        )
                        .into(),
                        None => Space::new().into(),
                    }
                }),
        )
    }

    fn update(
        &mut self,
        message: PowerIndicatorMessage,
        _input: PowerInput<'_>,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<PowerIndicatorMessage>> {
        if let PowerIndicatorMessage::Charger(delivery) = message {
            self.charger.receive(delivery, clock);
        }
        NodeAction::None
    }

    fn reading_changed(
        &mut self,
        input: PowerInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<PowerIndicatorMessage>> {
        self.state
            .indicator_mut()
            .observed(flow_look(input, config).severity, config, clock)
    }

    fn subscription(
        &self,
        _input: PowerInput<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<PowerIndicatorMessage> {
        match liveness {
            Liveness::Open => {
                source_subscription(ChargerSupplySource).map(PowerIndicatorMessage::Charger)
            }
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }
}
