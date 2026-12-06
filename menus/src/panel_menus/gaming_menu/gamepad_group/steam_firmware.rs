use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionWidget, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::gamepad_controller_input::{
    evdev_gamepad_devices::{InputRoute, PhysicalGamepadLink},
    steam_input_facts::{FirmwareStatus, SteamInputFacts},
};
use sottomano_toml_config::{Config, severity::Severity};

use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode},
    },
    panel_menus::gaming_menu::gamepad_group::{GamepadInteraction, GamepadMessage},
};

pub struct SteamFirmware {
    pub facts: SteamInputFacts,
}

impl SteamFirmware {
    #[must_use]
    pub fn has_pending_update(facts: &SteamInputFacts) -> bool {
        facts.controller_firmware == FirmwareStatus::UpdatePending
            || facts.dongle_firmware == FirmwareStatus::UpdatePending
    }

    fn pending_hardware(&self) -> Vec<LabeledValue> {
        [
            (self.facts.controller_firmware, "Controller"),
            (self.facts.dongle_firmware, "Puck dongle"),
        ]
        .into_iter()
        .filter(|(status, _)| *status == FirmwareStatus::UpdatePending)
        .map(|(_, hardware)| LabeledValue::new(hardware, "update available"))
        .collect()
    }
}

impl<'model> PanelNode<'model> for SteamFirmware {
    type Message = GamepadMessage;
    type Interaction = GamepadInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Firmware update")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::ArrowCircleUp(Weight::Regular).into())
    }

    fn status(&self) -> StatusLook {
        StatusLook {
            severity: Severity::Warning,
            ..StatusLook::default()
        }
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        vec![
            Section::new("Firmware", dictionary_table(self.pending_hardware())),
            Section::new(
                "Reported by Steam",
                SectionWidget::paragraph(
                    "Steam's hardware updater found newer firmware during its last check."
                        .to_owned(),
                ),
            ),
        ]
    }
}

impl<'model> Indicator<'model> for SteamFirmware {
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
            label: ReadoutLabel::Labeled("firmware update".to_owned()),
            ..IndicatorReadout::default()
        }
    }
}

impl SteamFirmware {
    pub(super) fn pending(link: &PhysicalGamepadLink) -> Option<Self> {
        let InputRoute::SteamInput(facts) = link.input_route else {
            return None;
        };
        SteamFirmware::has_pending_update(&facts).then_some(SteamFirmware { facts })
    }
}
