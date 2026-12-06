use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::battery_power_profiles::upower_battery_state::{
    Battery, ChargeStatus,
};
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::{f64::Ratio, ratio::percent};

use super::{PowerGroup, battery_refresh};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutGauge},
        panel_node::{Held, Indicator, PanelNode, Refresh},
    },
    panel_menus::hardware_menu::power_group::{
        PowerInteraction, PowerMessage, charger_connection::ChargerConnection,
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

pub struct BatteryCharge<'model> {
    pub power: &'model PowerGroup,
}

impl<'model> PanelNode<'model> for BatteryCharge<'model> {
    type Message = PowerMessage;
    type Interaction = PowerInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(CHARGE_INDICATOR_NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(match self.power.battery.get() {
            Some(battery) => ChargerConnection::from(battery).battery_glyph(battery.capacity),
            None => BATTERY_CHARGE_GLYPH.into(),
        })
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.power
            .battery
            .sections_described_by(battery_hover_card)
            .into_iter()
            .chain(
                self.power
                    .battery
                    .sections_described_by(|battery| vec![Section::from(battery)]),
            )
            .collect()
    }
}

impl<'model> Indicator<'model> for BatteryCharge<'model> {
    type Reading = Battery;

    fn reading(&self) -> Held<'model, Battery> {
        Held::from(&self.power.battery)
    }

    fn readout(
        &self,
        battery: &'model Battery,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            gauge: ReadoutGauge::Gauged {
                fill: battery.capacity,
                live: battery.capacity,
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        battery: &'model Battery,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(
            CHARGE_INDICATOR_NAME,
            ChargerConnection::from(battery).status_look(capacity_state(battery.capacity)),
        )
    }

    fn refresh(&self, _config: &Config) -> Refresh<PowerMessage, PowerInteraction> {
        Refresh::Interaction(battery_refresh())
    }
}
