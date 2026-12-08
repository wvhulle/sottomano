use chrono::Locale;
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, NodeValue, PanelItem, PanelNode,
    },
    subscribed_snapshot::SubscribedSnapshot,
};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, SectionTable, dictionary_table,
            hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        menu_row_metrics::menu_metrics, status_look::StatusLook, themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    SnapshotFetch,
    battery_power_profiles::upower_battery_state::{
        Battery, ChargeStatus, ChargerLimit, ChargerSupply,
    },
};
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::{f64::Power, power::watt};

use super::{
    PowerReadings, PowerRowFromParent, charger_connection::ChargerConnection,
    power_profile::power_profile_control::PowerProfileControl,
};

const POWER_WARN_W: f64 = 10.0;
const POWER_CRITICAL_W: f64 = 20.0;

pub const POWER_FLOW_INDICATOR_NAME: &str = "Power flow";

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

    pub fn unplugged_state(&self) -> StatusLook {
        if self.status != ChargeStatus::Discharging {
            StatusLook::default()
        } else if self.power > Power::new::<watt>(POWER_CRITICAL_W) {
            StatusLook {
                severity: Severity::Critical,
                ..StatusLook::default()
            }
        } else if self.power > Power::new::<watt>(POWER_WARN_W) {
            StatusLook {
                severity: Severity::Warning,
                ..StatusLook::default()
            }
        } else {
            StatusLook::default()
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

pub fn power_draw(readings: &PowerReadings, profile: &PowerProfileControl) -> Option<PowerDraw> {
    readings
        .battery
        .get()
        .map(|battery| PowerDraw::battery_draw(battery, profile.expected_draw()))
}

pub struct PowerFlow {
    pub charger: SubscribedSnapshot<ChargerSupply>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum PowerFlowMessage {
    Charger(SnapshotFetch<ChargerSupply>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for PowerFlowMessage {
    fn from(message: NodeStateMessage) -> Self {
        PowerFlowMessage::State(message)
    }
}

impl PowerFlow {
    pub fn flow_alert<Message>(&self, draw: &PowerDraw) -> NodeAlert<Message> {
        NodeAlert::from(draw.connection().status_look(draw.unplugged_state()))
    }
}

impl PanelNode for PowerFlow {
    type Message = PowerFlowMessage;
    type FromParent<'parent> = PowerRowFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, PowerFlowMessage> {
        fn value_view<'node>(
            config: &'node Config,
            from_parent: PowerRowFromParent<'node>,
        ) -> Element<'node, PowerFlowMessage> {
            NodeValue::from(&from_parent.readings.battery)
                .unlisted_while_missing()
                .view(config, move |_battery| {
                    match power_draw(from_parent.readings, from_parent.profile) {
                        Some(draw) => panel_figures(
                            &config.theme.font,
                            draw.flow_label(config.calendar.locale),
                        )
                        .into(),
                        None => Space::new().into(),
                    }
                })
        }

        fn icon_view<'node>(
            config: &Config,
            from_parent: PowerRowFromParent<'_>,
        ) -> Element<'node, PowerFlowMessage> {
            let look = match power_draw(from_parent.readings, from_parent.profile) {
                Some(draw) => draw.connection().status_look(draw.unplugged_state()),
                None => StatusLook::default(),
            };

            IconGlyph::from(
                match power_draw(from_parent.readings, from_parent.profile) {
                    Some(draw) if draw.connection().feeds_from_charger() => {
                        Phosphor::PlugCharging(Weight::Regular)
                    }
                    Some(_) | None => Phosphor::Lightning(Weight::Regular),
                },
            )
            .view(config.theme.font.icon_size_px, look.glyph_color())
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, from_parent))
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, from_parent))
                .value(value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent),
        }
    }

    fn update(
        &mut self,
        message: PowerFlowMessage,
        _config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<PowerFlowMessage> {
        match message {
            PowerFlowMessage::Charger(delivery) => {
                self.charger.receive(delivery, clock);
                NodeAction::None
            }
            PowerFlowMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<PowerFlowMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Open => {
                snapshot_subscription::<ChargerSupply>(()).map(PowerFlowMessage::Charger)
            }
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }
}

impl CardedNode for PowerFlow {
    fn name(&self) -> NodeName {
        NodeName::fixed(POWER_FLOW_INDICATOR_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let readings = from_parent.readings;
        let profile = from_parent.profile;
        let sections = [
            readings.battery.section(|battery| {
                SectionBody::from(&PowerDraw::battery_draw(battery, profile.expected_draw()))
            }),
            self.charger.section(charger_supply_section),
        ];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
