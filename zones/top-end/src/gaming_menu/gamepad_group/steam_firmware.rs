use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use gamepad_steer_proxy::{
    connected_gamepads::{InputRoute, PhysicalGamepadLink},
    steam_input_facts::{FirmwareStatus, SteamInputFacts},
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, Presence, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_keys::controller_indicators::ControllerIndicatorKey,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{ControllerGroup, ControllerIndicatorMessage, ControllerInput};
pub struct SteamFirmware {
    pub facts: SteamInputFacts,
}

impl SteamFirmware {
    fn status_look() -> StatusLook {
        StatusLook {
            activity: Activity::On,
            severity: Severity::Warning,
        }
    }

    fn label() -> String {
        "firmware update".to_owned()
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

impl From<&SteamFirmware> for SectionBody {
    fn from(steam_firmware: &SteamFirmware) -> Self {
        SectionBody {
            caption: Caption::Captioned(
                "Steam's hardware updater found newer firmware during its last check.".into(),
            ),
            content: SectionContent::Table(dictionary_table(steam_firmware.pending_hardware())),
        }
    }
}

impl SteamFirmware {
    pub(super) fn pending(link: &PhysicalGamepadLink) -> Option<Self> {
        let InputRoute::SteamInput(facts) = link.input_route else {
            return None;
        };
        facts
            .has_pending_update()
            .then_some(SteamFirmware { facts })
    }
}

pub struct SteamFirmwareUpdate {
    pub state: ChildState,
    pub sections: BTreeMap<SteamFirmwareSection, SectionNode<SteamFirmwareUpdate>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SteamFirmwareSection {
    Firmware,
}

impl Default for SteamFirmwareUpdate {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                SteamFirmwareSection::Firmware,
                SectionNode::<SteamFirmwareUpdate>::listed(
                    "Firmware",
                    |_node, input, _config, _clock| {
                        input
                            .gamepad_state
                            .controllers
                            .titled_section("Firmware", |_| {
                                match SteamFirmware::pending(input.link) {
                                    Some(firmware) => SectionBody::from(&firmware),
                                    None => SectionBody::from(dictionary_table([])),
                                }
                            })
                    },
                ),
            )]),
        }
    }
}

impl Display for SteamFirmwareUpdate {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        ControllerIndicatorKey::Firmware.fmt(formatter)
    }
}

impl Index<SteamFirmwareSection> for SteamFirmwareUpdate {
    type Output = SectionNode<SteamFirmwareUpdate>;

    fn index(&self, section: SteamFirmwareSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for SteamFirmwareUpdate {
    type ChildKey = SteamFirmwareSection;
    type Child = SectionNode<SteamFirmwareUpdate>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ControllerInput<'parent>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = SteamFirmwareSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ControllerGroup> for SteamFirmwareUpdate {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: ControllerInput<'_>, _clock: Clock) -> Presence {
        match SteamFirmware::pending(input.link) {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }
    fn node_glyph(&self) -> IconGlyph {
        Phosphor::ArrowCircleUp(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _input: ControllerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ControllerIndicatorMessage> {
        status_glyph(
            self.node_glyph(),
            SteamFirmware::status_look(),
            config.theme.font.icon_size_px,
        )
    }
    fn value<'node>(
        &'node self,
        _input: ControllerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ControllerIndicatorMessage> {
        ControlledValue::Uncontrolled(
            panel_text(&config.theme.font, SteamFirmware::label())
                .style(SteamFirmware::status_look().text_style())
                .into(),
        )
    }
}
