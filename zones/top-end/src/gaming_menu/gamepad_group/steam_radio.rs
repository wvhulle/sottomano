use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use gamepad_steer_proxy::{
    connected_gamepads::{GamepadTransport, InputRoute, PhysicalGamepadLink},
    steam_input_facts::{RadioReading, RadioSignalSample, SteamInputFacts},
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
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook, themed_text::panel_text},
};
use sottomano_toml_config::Config;

use super::{ControllerGroup, ControllerIndicatorMessage, ControllerInput};
pub struct SteamRadio {
    pub signal: RadioSignalSample,
}

impl SteamRadio {
    fn status_look() -> StatusLook {
        StatusLook::default()
    }

    fn label(&self) -> String {
        self.signal.signal_power.to_string()
    }
}

impl From<&SteamRadio> for SectionBody {
    fn from(steam_radio: &SteamRadio) -> Self {
        SectionBody {
            caption: Caption::Captioned(
                "Read from the link reports in Steam's controller log.".into(),
            ),
            content: SectionContent::Table(dictionary_table([
                LabeledValue::new("Signal", steam_radio.signal.signal_power.to_string()),
                LabeledValue::new("Channel", steam_radio.signal.channel.to_string()),
            ])),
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

pub struct SteamRadioSignal {
    pub state: ChildState,
    pub sections: BTreeMap<SteamRadioSection, SectionNode<SteamRadioSignal>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SteamRadioSection {
    PuckLink,
}

impl Default for SteamRadioSignal {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                SteamRadioSection::PuckLink,
                SectionNode::<SteamRadioSignal>::listed(
                    "Radio link to the Puck",
                    |_node, input, _config, _clock| {
                        input.gamepad_state.controllers.titled_section(
                            "Radio link to the Puck",
                            |_| match SteamRadio::measured(input.link) {
                                Some(radio) => SectionBody::from(&radio),
                                None => SectionBody::from(dictionary_table([])),
                            },
                        )
                    },
                ),
            )]),
        }
    }
}

impl Display for SteamRadioSignal {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        ControllerIndicatorKey::Radio.fmt(formatter)
    }
}

impl Index<SteamRadioSection> for SteamRadioSignal {
    type Output = SectionNode<SteamRadioSignal>;

    fn index(&self, section: SteamRadioSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for SteamRadioSignal {
    type ChildKey = SteamRadioSection;
    type Child = SectionNode<SteamRadioSignal>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ControllerInput<'parent>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = SteamRadioSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ControllerGroup> for SteamRadioSignal {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: ControllerInput<'_>, _clock: Clock) -> Presence {
        match SteamRadio::measured(input.link) {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }
    fn node_glyph(&self) -> IconGlyph {
        Phosphor::CellSignalHigh(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _input: ControllerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ControllerIndicatorMessage> {
        status_glyph(
            self.node_glyph(),
            SteamRadio::status_look(),
            config.theme.font.icon_size_px,
        )
    }
    fn value<'node>(
        &'node self,
        input: ControllerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ControllerIndicatorMessage> {
        match SteamRadio::measured(input.link) {
            Some(radio) => ControlledValue::Uncontrolled(
                panel_text(&config.theme.font, radio.label())
                    .style(SteamRadio::status_look().text_style())
                    .into(),
            ),
            None => ControlledValue::Absent,
        }
    }
}
