use chrono::Locale;
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, Subscription, widget::Space};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, SectionTable, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        menu_row_metrics::menu_metrics, status_look::StatusLook, themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    SnapshotFetch,
    battery_power_profiles::upower_battery_state::{Battery, ChargeStatus, ChargerSupply},
};
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::{f64::Power, power::watt};

use super::{
    PowerReadings, PowerRowInput, charger_connection::ChargerConnection,
    power_profile::power_profile_control::PowerProfileControl,
};
use crate::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        HoverCarded, IndicatorState, Liveness, NodeAction, NodeCard, NodePlace, NodeStateMessage,
        NodeValue, PanelItem, PanelNode,
    },
    subscribed_snapshot::SubscribedSnapshot,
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

    fn breakdown_on_battery(&self) -> Vec<Section> {
        vec![Section::new("On battery", self.battery_feeds_table())]
    }

    fn battery_feeds_table(&self) -> SectionTable {
        dictionary_table([LabeledValue::new("Laptop", Quantity::power(self.power))])
    }

    fn breakdown_on_ac(&self) -> Vec<Section> {
        vec![Section::new("Power split", self.charger_feeds_table())]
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

fn charger_rating_table(charger: &ChargerSupply) -> SectionTable {
    match charger {
        ChargerSupply::Online(limit) => dictionary_table([
            LabeledValue::new("Rated", Quantity::power(limit.power())),
            LabeledValue::new("Voltage", Quantity::voltage(limit.voltage)),
            LabeledValue::new("Current", Quantity::current(limit.current)),
        ]),
        ChargerSupply::NoChargerOnline => dictionary_table([]),
    }
}

pub fn charger_supply_sections(charger_supply: &ChargerSupply) -> Vec<Section> {
    match charger_supply {
        ChargerSupply::Online(_) => vec![Section::new(
            "Charger connected",
            charger_rating_table(charger_supply),
        )],
        ChargerSupply::NoChargerOnline => Vec::new(),
    }
}

impl PowerDraw {
    pub fn hover_card(&self) -> Vec<Section> {
        if self.connection().feeds_from_charger() {
            self.breakdown_on_ac()
        } else {
            self.breakdown_on_battery()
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
    type Input<'input> = PowerRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PowerRowInput<'node>,
    ) -> Element<'node, PowerFlowMessage> {
        fn value_view<'node>(
            config: &'node Config,
            input: PowerRowInput<'node>,
        ) -> Element<'node, PowerFlowMessage> {
            NodeValue::from(&input.readings.battery)
                .unlisted_while_missing()
                .view(config, move |_battery| {
                    match power_draw(input.readings, input.profile) {
                        Some(draw) => {
                            panel_text(&config.theme.font, draw.flow_label(config.calendar.locale))
                                .into()
                        }
                        None => Space::new().into(),
                    }
                })
        }

        fn icon_view<'node>(
            config: &Config,
            input: PowerRowInput<'_>,
        ) -> Element<'node, PowerFlowMessage> {
            let look = match power_draw(input.readings, input.profile) {
                Some(draw) => draw.connection().status_look(draw.unplugged_state()),
                None => StatusLook::default(),
            };

            IconGlyph::from(match power_draw(input.readings, input.profile) {
                Some(draw) if draw.connection().feeds_from_charger() => {
                    Phosphor::PlugCharging(Weight::Regular)
                }
                Some(_) | None => Phosphor::Lightning(Weight::Regular),
            })
            .view(config.theme.font.icon_size_px, look.glyph_color())
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, input))
                    .value(value_view(config, input))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config, input))
                .value(value_view(config, input))
                .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, input),
        }
    }

    fn update(
        &mut self,
        message: PowerFlowMessage,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<PowerFlowMessage> {
        match message {
            PowerFlowMessage::Charger(delivery) => {
                self.charger.receive(delivery, clock);
                NodeAction::None
            }
            PowerFlowMessage::State(message) => self.state.update(message),
        }
    }

    fn subscription(&self, _config: &Config) -> Subscription<PowerFlowMessage> {
        match self.state.liveness() {
            Liveness::Open => {
                snapshot_subscription::<ChargerSupply>(()).map(PowerFlowMessage::Charger)
            }
            Liveness::Pinned | Liveness::Watched | Liveness::Closed => Subscription::none(),
        }
    }
}

impl HoverCarded for PowerFlow {
    type CardInput<'input> = PowerRowInput<'input>;

    fn name(&self) -> NodeName {
        NodeName::fixed(POWER_FLOW_INDICATOR_NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.readings;
        let profile = input.profile;
        let sections = 'sections: {
            let Some(draw) = power_draw(readings, profile) else {
                break 'sections Vec::new();
            };
            let charger_sections = if draw.connection().feeds_from_charger() {
                self.charger.sections_described_by(charger_supply_sections)
            } else {
                Vec::new()
            };
            charger_sections
                .into_iter()
                .chain(readings.battery.hover_card_with(draw.hover_card()))
                .collect()
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
