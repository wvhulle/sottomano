use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use sottomano_surfaces::hover_cards::hardware_identity_sections::HardwareIdentity;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, status_look::StatusLook},
};
use sottomano_system_readings::battery_power_profiles::upower_battery_state::{
    Battery, ChargeStatus,
};
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::{f64::Ratio, ratio::percent};

use super::{PowerReadings, PowerRowInput, charger_connection::ChargerConnection};
use crate::group_indicators::{
    gauge::Gauge,
    indicator_alert::NodeAlert,
    node_tree::{
        HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, NodeValue,
        PanelItem, PanelNode,
    },
};

pub const CHARGE_INDICATOR_NAME: &str = "Charge";

pub(super) const BATTERY_CHARGE_GLYPH: Phosphor = Phosphor::BatteryFull(Weight::Regular);

fn capacity_state(capacity: Ratio) -> StatusLook {
    if capacity <= Ratio::new::<percent>(15.0) {
        StatusLook {
            severity: Severity::Critical,
            ..StatusLook::default()
        }
    } else if capacity <= Ratio::new::<percent>(30.0) {
        StatusLook {
            severity: Severity::Warning,
            ..StatusLook::default()
        }
    } else {
        StatusLook::default()
    }
}

pub fn battery_hover_card(battery: &Battery) -> Vec<Section> {
    vec![Section::new(
        "Battery level",
        dictionary_table(
            [
                Some(LabeledValue::new(
                    "Level",
                    Quantity::share(battery.capacity),
                )),
                (battery.status != ChargeStatus::Unreported)
                    .then(|| LabeledValue::new("Status", battery.status.as_str())),
                Some(LabeledValue::new(
                    "Remaining",
                    Quantity::energy(battery.energy),
                )),
            ]
            .into_iter()
            .flatten(),
        ),
    )]
}

pub struct BatteryCharge {
    pub state: IndicatorState,
}

fn battery_look(battery: &Battery) -> StatusLook {
    ChargerConnection::from(battery).status_look(capacity_state(battery.capacity))
}

impl BatteryCharge {
    pub fn charge_alert<Message>(&self, battery: &Battery) -> NodeAlert<Message> {
        NodeAlert::from(battery_look(battery))
    }

    pub fn icon_view<'node, Message: 'node>(
        config: &Config,
        readings: &PowerReadings,
    ) -> Element<'node, Message> {
        let look = match readings.battery.get() {
            Some(battery) => battery_look(battery),
            None => StatusLook::default(),
        };

        match readings.battery.get() {
            Some(battery) => ChargerConnection::from(battery).battery_glyph(battery.capacity),
            None => IconGlyph::from(BATTERY_CHARGE_GLYPH),
        }
        .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    pub fn value_view<'node, Message: 'node>(
        config: &'node Config,
        readings: &'node PowerReadings,
    ) -> Element<'node, Message> {
        NodeValue::from(&readings.battery).view(config, |battery| {
            Gauge::new(
                battery.capacity,
                battery_look(battery),
                config.theme.font.icon_size_px,
                config.theme.line_widths.fill_gauges,
            )
            .into()
        })
    }
}

impl PanelNode for BatteryCharge {
    type Message = NodeStateMessage;
    type Input<'input> = PowerRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PowerRowInput<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| Self::icon_view(config, input.readings))
                    .value(Self::value_view(config, input.readings))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(Self::icon_view(config, input.readings))
                .value(Self::value_view(config, input.readings))
                .view(&self.state, config),
            NodePlace::Handle(_) => Self::value_view(config, input.readings),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message)
    }
}

impl HoverCarded for BatteryCharge {
    type CardInput<'input> = PowerRowInput<'input>;

    fn name(&self) -> NodeName {
        NodeName::fixed(CHARGE_INDICATOR_NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.readings;
        let sections = {
            readings
                .battery
                .sections_described_by(battery_hover_card)
                .into_iter()
                .chain(
                    readings
                        .battery
                        .sections_described_by(|battery| HardwareIdentity::from(battery).into_iter().collect()),
                )
                .collect()
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
