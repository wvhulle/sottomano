use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
    theming::text_color,
    value_controls::{RadioMark, SwitchResponse, TogglePosition, radio_mark},
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, MissingCause,
    NodeAction, NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{engaged_looks::status_glyph, menu_row_metrics::menu_metrics},
};
use sottomano_system_readings::media_playback_audio::pipewire_audio::{
    AudioGraphSource, AudioNodeName, DefaultStanding, DeviceFlow,
};
use sottomano_toml_config::Config;

pub struct AudioDevice {
    pub node_name: AudioNodeName,
    pub flow: DeviceFlow,
    pub name: NodeName,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum AudioDeviceMessage {
    MakeDefault,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for AudioDeviceMessage {
    fn from(message: NodeStateMessage) -> Self {
        AudioDeviceMessage::State(message)
    }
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

impl AudioDevice {
    fn standing(&self, audio: &LatestSourceValue<AudioGraphSource>) -> Option<DefaultStanding> {
        audio
            .get()?
            .default_candidates()
            .into_iter()
            .find(|candidate| candidate.node_name == self.node_name)
            .map(|candidate| candidate.standing)
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        audio: &LatestSourceValue<AudioGraphSource>,
        placement: DrawPlacement,
    ) -> Element<'node, AudioDeviceMessage> {
        let glyph = IconGlyph::from(match self.flow {
            DeviceFlow::Output => Phosphor::SpeakerHigh(Weight::Regular),
            DeviceFlow::Input => Phosphor::Microphone(Weight::Regular),
        });
        let size = config.theme.font.icon_size_px;
        let unselected = status_glyph(glyph, MissingCause::Absent.status_look(), size);
        match self.standing(audio) {
            Some(DefaultStanding::Default) => glyph.view(size, text_color),
            Some(DefaultStanding::Selectable) => match placement {
                DrawPlacement::MenuRow(_) | DrawPlacement::MenuHeader(_) => {
                    glyph.view(size, text_color)
                }
                DrawPlacement::PanelItem | DrawPlacement::Handle(_) => unselected,
            },
            Some(DefaultStanding::Unplugged) | None => unselected,
        }
    }

    fn radio_view(
        &self,
        config: &Config,
        audio: &LatestSourceValue<AudioGraphSource>,
    ) -> RadioMark {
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

impl PanelNode for AudioDevice {
    type Message = AudioDeviceMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<AudioGraphSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        audio: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, AudioDeviceMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, audio)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name.to_string())
                        .icon(move |_engagement| self.icon_view(config, audio, placement))
                        .value(self.radio_view(config, audio))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config, audio, placement))
                .pressed_by(self.gestures(config, audio))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.icon_view(config, audio, placement),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        audio: Self::FromParent<'node>,
    ) -> NodeGestures<'node, AudioDeviceMessage> {
        match self.standing(audio) {
            Some(DefaultStanding::Selectable) => NodeGestures {
                gestures: vec![NodeGesture {
                    gesture: MouseGesture::LeftClick,
                    does: Cow::Borrowed(match self.flow {
                        DeviceFlow::Output => "make it the default output",
                        DeviceFlow::Input => "make it the default input",
                    }),
                    response: GestureResponse::Sends(AudioDeviceMessage::MakeDefault),
                }],
            },
            Some(DefaultStanding::Default | DefaultStanding::Unplugged) | None => {
                NodeGestures::default()
            }
        }
    }

    fn update(
        &mut self,
        message: AudioDeviceMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<AudioDeviceMessage> {
        match message {
            AudioDeviceMessage::State(message) => self.state.update(message, parent_state),
            AudioDeviceMessage::MakeDefault => NodeAction::None,
        }
    }
}

impl CardedNode for AudioDevice {
    fn name(&self) -> NodeName {
        self.name.clone()
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        audio: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, audio)
            .hover_card([audio.section(|_graph| {
                let standing_cell = self
                    .standing(audio)
                    .map(|standing| LabeledValue::new("State", standing_label(standing)));
                SectionBody::from(dictionary_table(
                    [
                        LabeledValue::new("Direction", flow_label(self.flow)),
                        LabeledValue::new("Node", self.node_name.to_string()),
                    ]
                    .into_iter()
                    .chain(standing_cell),
                ))
            })])
    }
}
