use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
    theming::text_color,
    value_controls::{RadioMark, SwitchResponse, TogglePosition, radio_mark},
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, GestureResponse, IndicatorNode, MissingCause, NodeGestures, PressStates,
    SectionNode,
    panel_node::PanelNode,
    press_states::{PressNode, PressOffer},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_keys::audio_indicators::AudioDeviceKey,
    shell_theme::engaged_looks::status_glyph,
};
use sottomano_system_readings::{
    Source,
    media_playback_audio::pipewire_audio::{AudioGraphSource, DefaultStanding, DeviceFlow},
};
use sottomano_toml_config::Config;

use super::{AudioGroup, AudioIndicatorMessage, AudioInput, AudioReading};

#[derive(Clone, Copy)]
enum DevicePlacement {
    MenuRow,
    Panel,
}

const fn flow_label(flow: DeviceFlow) -> &'static str {
    match flow {
        DeviceFlow::Output => "output",
        DeviceFlow::Input => "input",
    }
}

const fn standing_label(standing: DefaultStanding) -> &'static str {
    match standing {
        DefaultStanding::Default => "default",
        DefaultStanding::Selectable => "available",
        DefaultStanding::Unplugged => "unplugged",
    }
}

pub(super) const fn flow_glyph(flow: DeviceFlow) -> Phosphor {
    match flow {
        DeviceFlow::Output => Phosphor::SpeakerHigh(Weight::Regular),
        DeviceFlow::Input => Phosphor::Microphone(Weight::Regular),
    }
}

pub struct AudioDevice {
    pub state: ChildState,
    pub device: AudioDeviceKey,
    pub flow: DeviceFlow,
    pub sections: BTreeMap<AudioDeviceSection, SectionNode<AudioDevice>>,
    pub press_states: PressStates<AudioDevice, ()>,
}

impl AudioDevice {
    pub(crate) fn listed_sections() -> BTreeMap<AudioDeviceSection, SectionNode<AudioDevice>> {
        BTreeMap::from([(
            AudioDeviceSection::Device,
            SectionNode::<AudioDevice>::listed(
                AudioGraphSource::NAME,
                |node, input, _config, _clock| {
                    input.graph.section(|_graph| {
                        let standing_cell = node
                            .standing(input.graph)
                            .map(|standing| LabeledValue::new("State", standing_label(standing)));
                        SectionBody::from(dictionary_table(
                            [
                                LabeledValue::new("Direction", flow_label(node.flow)),
                                LabeledValue::new("Node", node.device.node_name.to_string()),
                            ]
                            .into_iter()
                            .chain(standing_cell),
                        ))
                    })
                },
            ),
        )])
    }

    pub(crate) fn listed_presses(flow: DeviceFlow) -> PressStates<AudioDevice, ()> {
        PressStates {
            current: |node, input| match node.standing(input.graph) {
                Some(DefaultStanding::Selectable) => PressOffer::Offered(()),
                Some(DefaultStanding::Default | DefaultStanding::Unplugged) | None => {
                    PressOffer::Unoffered
                }
            },
            presses: BTreeMap::from([(
                (),
                vec![PressNode {
                    gesture: MouseGesture::LeftClick,
                    does: match flow {
                        DeviceFlow::Output => "make it the default output",
                        DeviceFlow::Input => "make it the default input",
                    },
                    respond: |node: &AudioDevice, (), _input, _config| {
                        GestureResponse::Sends(AudioIndicatorMessage::MakeDefault {
                            flow: node.flow,
                            node_name: node.device.node_name.clone(),
                        })
                    },
                }],
            )]),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioDeviceSection {
    Device,
}

impl AudioDevice {
    #[must_use]
    pub fn new(device: AudioDeviceKey, flow: DeviceFlow) -> Self {
        Self {
            state: ChildState::default(),
            device,
            flow,
            sections: Self::listed_sections(),
            press_states: Self::listed_presses(flow),
        }
    }

    fn standing(&self, audio: &AudioReading) -> Option<DefaultStanding> {
        audio
            .get()?
            .default_candidates()
            .into_iter()
            .find(|candidate| candidate.node_name == self.device.node_name)
            .map(|candidate| candidate.standing)
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        audio: &AudioReading,
        placement: DevicePlacement,
    ) -> Element<'node, AudioIndicatorMessage> {
        let glyph = IconGlyph::from(flow_glyph(self.flow));
        let size = config.theme.font.icon_size_px;
        let unselected = status_glyph(glyph, MissingCause::Absent.status_look(), size);
        match self.standing(audio) {
            Some(DefaultStanding::Default) => glyph.view(size, text_color),
            Some(DefaultStanding::Selectable) => match placement {
                DevicePlacement::MenuRow => glyph.view(size, text_color),
                DevicePlacement::Panel => unselected,
            },
            Some(DefaultStanding::Unplugged) | None => unselected,
        }
    }

    fn radio_view(&self, config: &Config, audio: &AudioReading) -> RadioMark {
        let radio = |toggle_position, response| {
            radio_mark(
                toggle_position,
                config.theme.line_widths.outlines_and_dividers,
            )
            .size(config.theme.font.icon_size_px)
            .response(response)
        };
        match self.standing(audio) {
            Some(DefaultStanding::Default) => radio(TogglePosition::On, SwitchResponse::Pressable),
            Some(DefaultStanding::Selectable) => {
                radio(TogglePosition::Off, SwitchResponse::Pressable)
            }
            Some(DefaultStanding::Unplugged) | None => {
                radio(TogglePosition::Off, SwitchResponse::Inert)
            }
        }
    }
}

impl Display for AudioDevice {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.device.device_label)
    }
}

impl Index<AudioDeviceSection> for AudioDevice {
    type Output = SectionNode<AudioDevice>;

    fn index(&self, section: AudioDeviceSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for AudioDevice {
    type ChildKey = AudioDeviceSection;
    type Child = SectionNode<AudioDevice>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = AudioInput<'parent>;
    type Message = AudioIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = AudioDeviceSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<AudioGroup> for AudioDevice {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        flow_glyph(self.flow).into()
    }

    fn icon<'node>(
        &'node self,
        input: AudioInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, AudioIndicatorMessage> {
        self.icon_view(config, input.graph, DevicePlacement::MenuRow)
    }
    fn value<'node>(
        &'node self,
        input: AudioInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, AudioIndicatorMessage> {
        ControlledValue::Uncontrolled(self.radio_view(config, input.graph).into())
    }

    fn pinned_view<'node>(
        &'node self,
        input: AudioInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, AudioIndicatorMessage> {
        self.icon_view(config, input.graph, DevicePlacement::Panel)
    }

    fn gestures<'node>(
        &'node self,
        input: AudioInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, AudioIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
