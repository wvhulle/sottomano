use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionWidget, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::{
    gamepad_controller_input::{
        evdev_gamepad_devices::{GamepadTransport, InputRoute, PhysicalGamepadLink},
        steam_input_facts::{RadioReading, SteamInputFacts},
    },
    steam_client_files::steam_log_lines::controller_log_lines::RadioSignalSample,
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode},
    },
    panel_menus::gaming_menu::gamepad_group::{GamepadInteraction, GamepadMessage},
};

const STRONG_SIGNAL_DBM: i16 = -60;
const MEDIUM_SIGNAL_DBM: i16 = -75;

pub struct SteamRadio {
    pub signal: RadioSignalSample,
}

impl SteamRadio {
    fn hover_card(&self) -> Vec<Section> {
        vec![
            Section::new(
                "Radio link to the Puck",
                dictionary_table([
                    LabeledValue::new("Signal", format!("{} dBm", self.signal.rssi_dbm)),
                    LabeledValue::new("Channel", self.signal.channel.to_string()),
                ]),
            ),
            Section::new(
                "Measured by Steam",
                SectionWidget::paragraph(
                    "Read from the link reports in Steam's controller log.".to_owned(),
                ),
            ),
        ]
    }
}

impl<'model> PanelNode<'model> for SteamRadio {
    type Message = GamepadMessage;
    type Interaction = GamepadInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Controller radio")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(
            if self.signal.rssi_dbm >= STRONG_SIGNAL_DBM {
                Phosphor::CellSignalHigh(Weight::Regular)
            } else if self.signal.rssi_dbm >= MEDIUM_SIGNAL_DBM {
                Phosphor::CellSignalMedium(Weight::Regular)
            } else {
                Phosphor::CellSignalLow(Weight::Regular)
            }
            .into(),
        )
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for SteamRadio {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(format!("{} dBm", self.signal.rssi_dbm)),
            ..IndicatorReadout::default()
        }
    }
}

impl SteamRadio {
    pub(super) fn measured(link: &PhysicalGamepadLink) -> Option<Self> {
        if matches!(link.transport, GamepadTransport::Bluetooth { .. }) {
            return None;
        }
        let InputRoute::SteamInput(SteamInputFacts {
            radio: RadioReading::Measured(signal),
            ..
        }) = link.input_route
        else {
            return None;
        };
        Some(SteamRadio { signal })
    }
}
