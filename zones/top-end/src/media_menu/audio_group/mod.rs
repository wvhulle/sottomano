use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    GroupNode, KeyedGroupMessage, toasting_indicator,
};
use sottomano_surfaces::menu_handles::menu_group_keys::MediaGroupKey;

use crate::media_menu::{MediaInput, MediaMenu, menu_routing::MediaMenuMessage};
mod audio_connection;
mod audio_device;
mod audio_device_listing;
mod channel_level_control;
mod channel_volume;
mod pipewire_volume_writes;

use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
    rc::Rc,
};

use corredo::{press_actions::MouseGesture, theming::text_color};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::readout_view,
    node_tree::{
        CardOffer, ChildEvent, DrawPlacement, GestureResponse, GroupHeadline, GroupState,
        HeadlineValue, IndicatorNode, KeyedChildEvent, MissingCause, NodeAction, NodeGestures,
        NodeOpening, NodeStateMessage, NodeValue, Presence, PressStates,
        panel_node::PanelNode,
        press_states::{PressNode, PressOffer},
    },
    slider_control::ControlMessage,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::shown_hover_card::AlertWatch, latest_source_value::LatestSourceValue,
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey},
    indicator_keys::audio_indicators::AudioIndicatorKey,
    notification_toasts::announced_change::ControlKind,
    shell_theme::engaged_looks::status_glyph,
};
use sottomano_system_readings::media_playback_audio::pipewire_audio::{
    AppliedChange, AudioGraphSource, AudioNodeName, ChannelLevels, DefaultChannel, DeviceFlow,
    Peaks, UnchosenDefaults,
};
use sottomano_toml_config::Config;

use self::{
    audio_connection::{AudioConnection, unchosen_defaults},
    channel_level_control::ChannelSliders,
    channel_volume::ChannelVolume,
};

pub type AudioReading = LatestSourceValue<AudioGraphSource>;

pub struct AudioGroup {
    pub sliders: ChannelSliders,
    pub indicators: BTreeMap<AudioIndicatorKey, Box<dyn IndicatorNode<AudioGroup>>>,
    pub press_states: PressStates<AudioGroup, ()>,
    pub state: GroupState,
}

#[derive(Clone, Copy)]
pub struct AudioInput<'parent> {
    pub graph: &'parent AudioReading,
    pub sliders: &'parent ChannelSliders,
    pub group_state: &'parent GroupState,
}

#[derive(Debug, Clone)]
pub enum AudioIndicatorMessage {
    VolumeControlled {
        kind: ControlKind,
        control: ControlMessage,
    },
    MakeDefault {
        flow: DeviceFlow,
        node_name: AudioNodeName,
    },
}

#[derive(Debug, Clone)]
pub enum AudioMessage {
    VolumeControlled {
        kind: ControlKind,
        control: ControlMessage,
    },
    Indicator(KeyedChildEvent<AudioIndicatorKey, AudioIndicatorMessage>),
    State(NodeStateMessage),
}

fn resolved_levels(channel: &DefaultChannel) -> Option<&ChannelLevels> {
    match channel {
        DefaultChannel::Resolved(levels) => Some(levels),
        DefaultChannel::Listing | DefaultChannel::NoDevice | DefaultChannel::Unchosen => None,
    }
}

fn volume_presence(kind: ControlKind, audio: &AudioReading) -> Presence {
    let Some(graph) = audio.get() else {
        return Presence::Unlisted;
    };
    let channel = match kind {
        ControlKind::Sink => graph.sink(),
        ControlKind::Source => graph.source(),
    };
    match resolved_levels(&channel) {
        Some(_) => Presence::Listed,
        None => Presence::Unlisted,
    }
}

impl From<KeyedChildEvent<AudioIndicatorKey, AudioIndicatorMessage>> for AudioMessage {
    fn from(event: KeyedChildEvent<AudioIndicatorKey, AudioIndicatorMessage>) -> Self {
        AudioMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for AudioMessage {
    fn from(message: NodeStateMessage) -> Self {
        AudioMessage::State(message)
    }
}

impl Index<AudioIndicatorKey> for AudioGroup {
    type Output = dyn IndicatorNode<AudioGroup>;

    fn index(&self, key: AudioIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for AudioGroup {
    type ChildKey = AudioIndicatorKey;
    type Child = dyn IndicatorNode<AudioGroup>;
    type ChildMessage = AudioIndicatorMessage;
    type ChildInput<'parent> = AudioInput<'parent>;
    type Message = AudioMessage;

    fn child_keys(&self) -> impl Iterator<Item = AudioIndicatorKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for AudioGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Audio.title())
    }
}

impl Default for AudioGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::Audio));
        Self {
            sliders: ChannelSliders::default(),
            indicators: {
                let indicators: [(AudioIndicatorKey, Box<dyn IndicatorNode<AudioGroup>>); 3] = [
                    (
                        AudioIndicatorKey::AudioConnection,
                        Box::new(AudioConnection::default()),
                    ),
                    (
                        AudioIndicatorKey::SpeakerVolume,
                        toasting_indicator(
                            AlertWatch::Watched,
                            ChannelVolume::from(ControlKind::Sink),
                        ),
                    ),
                    (
                        AudioIndicatorKey::MicrophoneVolume,
                        toasting_indicator(
                            AlertWatch::Watched,
                            ChannelVolume::from(ControlKind::Source),
                        ),
                    ),
                ];
                BTreeMap::from(indicators)
            },
            press_states: PressStates {
                current: |_group, input| match volume_presence(ControlKind::Sink, input.graph) {
                    Presence::Listed => PressOffer::Offered(()),
                    Presence::Unlisted => PressOffer::Unoffered,
                },
                presses: BTreeMap::from([(
                    (),
                    vec![PressNode {
                        gesture: MouseGesture::Scroll,
                        does: "change the output volume",
                        respond: |_group: &AudioGroup, (), _input, _config| {
                            GestureResponse::Scrolls(Rc::new(|delta| {
                                AudioMessage::VolumeControlled {
                                    kind: ControlKind::Sink,
                                    control: ControlMessage::Scroll(delta),
                                }
                            }))
                        },
                    }],
                )]),
            },
            state,
        }
    }
}

impl AudioGroup {
    fn icon_view<'node>(config: &Config, audio: &AudioReading) -> Element<'node, AudioMessage> {
        let glyph = IconGlyph::from(Phosphor::Equalizer(Weight::Regular));
        let size = config.theme.font.icon_size_px;
        if unchosen_defaults(audio) != UnchosenDefaults::Neither {
            return status_glyph(glyph, MissingCause::Failed.status_look(), size);
        }
        match volume_presence(ControlKind::Sink, audio) {
            Presence::Listed => glyph.view(size, text_color),
            Presence::Unlisted => status_glyph(glyph, MissingCause::Absent.status_look(), size),
        }
    }

    fn headline_value<'node>(
        &self,
        config: &'node Config,
        audio: &'node AudioReading,
    ) -> HeadlineValue<'node, AudioMessage> {
        let speaker = &self.sliders.speaker;
        HeadlineValue::Shown(NodeValue::from(audio).view(config, |graph| {
            let Some(_) = resolved_levels(&graph.sink()) else {
                return Space::new().into();
            };
            match readout_view(
                config,
                &speaker.indicator_face(config),
                &speaker.indicator_readout(config.calendar.locale),
            ) {
                Some(readout) => readout,
                None => Space::new().into(),
            }
        }))
    }
}

impl GroupNode for AudioGroup {
    type Parent = MediaMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: MediaInput<'node>) -> AudioInput<'node> {
        let graph = &input.audio_session.graph;
        AudioInput {
            graph,
            sliders: &self.sliders,
            group_state: &self.state,
        }
    }

    fn headline<'node>(
        &'node self,
        input: MediaInput<'node>,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        let audio = &input.audio_session.graph;
        GroupHeadline {
            title: self.to_string(),
            icon: Self::icon_view(config, audio),
            value: self.headline_value(config, audio),
            gestures: match placement {
                DrawPlacement::Handle(_) => NodeGestures::default(),
                DrawPlacement::PanelItem
                | DrawPlacement::GroupRow(_)
                | DrawPlacement::IndicatorRow(_) => {
                    self.press_states
                        .offered(self, self.child_input(input), config)
                }
            },
        }
    }
    fn headline_card<'node>(
        &'node self,
        input: MediaInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> CardOffer {
        CardOffer::Card(
            self.press_states
                .offered(self, self.child_input(input), config)
                .hover_card([]),
        )
    }

    fn parent_reading_changed(
        &mut self,
        input: MediaInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<AudioMessage> {
        let applied_change = input.audio_session.latest_change;
        let audio = &input.audio_session.graph;
        let Some(graph) = audio.get() else {
            self.sliders.meter(Peaks::default());
            self.clear_devices();
            return NodeAction::None;
        };
        self.sliders.meter(graph.peaks);
        match applied_change {
            AppliedChange::Measured => NodeAction::None,
            AppliedChange::Restructured => {
                self.sliders.follow_graph(graph);
                self.reconcile_devices(graph);
                Self::readings_changed(
                    &mut self.indicators,
                    |_key| true,
                    AudioInput {
                        graph: audio,
                        sliders: &self.sliders,
                        group_state: &self.state,
                    },
                    &self.state,
                    config,
                    clock,
                )
            }
        }
    }

    fn update(
        &mut self,
        message: AudioMessage,
        input: MediaInput<'_>,
        config: &Config,
        _clock: Clock,
    ) -> NodeAction<AudioMessage> {
        let audio_session = input.audio_session;
        match message {
            AudioMessage::VolumeControlled { kind, control }
            | AudioMessage::Indicator(KeyedChildEvent {
                event: ChildEvent::Node(AudioIndicatorMessage::VolumeControlled { kind, control }),
                ..
            }) => self.sliders.channel_control(
                kind,
                control,
                audio_session,
                config.sliders.scroll_step,
            ),
            AudioMessage::Indicator(KeyedChildEvent {
                event: ChildEvent::Node(AudioIndicatorMessage::MakeDefault { flow, node_name }),
                ..
            }) => {
                audio_session.choose_default(flow, node_name);
                NodeAction::None
            }
            AudioMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => Self::indicator_state_changed(&mut self.indicators, key, message, &self.state),
            AudioMessage::State(message) => {
                let opening_before = self.state.opening();
                let changed =
                    Self::group_state_changed(&mut self.indicators, message, &mut self.state);
                if opening_before == NodeOpening::Opened
                    && self.state.opening() == NodeOpening::Closed
                {
                    self.sliders.close();
                }
                changed
            }
        }
    }

    fn subscription(&self, _input: MediaInput<'_>, _config: &Config) -> Subscription<AudioMessage> {
        Subscription::none()
    }
}

impl From<KeyedGroupMessage<MediaGroupKey, AudioMessage>> for MediaMenuMessage {
    fn from(keyed: KeyedGroupMessage<MediaGroupKey, AudioMessage>) -> Self {
        MediaMenuMessage::Audio(keyed.message)
    }
}

impl TryFrom<MediaMenuMessage> for AudioMessage {
    type Error = MediaMenuMessage;

    fn try_from(message: MediaMenuMessage) -> Result<Self, MediaMenuMessage> {
        match message {
            MediaMenuMessage::Audio(message) => Ok(message),
            other => Err(other),
        }
    }
}
