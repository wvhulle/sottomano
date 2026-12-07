use sottomano_surfaces::hover_cards::hover_card_body::hover_card_source_delivery::HoverCard;

use crate::group_indicators::node_tree::{CardedNode, PlacedReading};
mod audio_connection;
mod audio_group_node;
mod channel_level_control;
mod channel_volume;
mod pipewire_volume_writes;

use std::{collections::HashMap, ops::RangeInclusive, sync::Arc};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Task, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::engaged_looks::status_glyph,
};
pub use sottomano_surfaces::{
    notification_toasts::announced_change::ControlKind, window_list::window_sounds::WindowSounds,
};
use sottomano_system_readings::{
    SnapshotSource,
    media_playback_audio::pipewire_audio::{
        AudioConnectError, AudioState, ChannelLevels, Commands, DefaultChannel, Peaks, Target,
        WindowSpectrum,
    },
};
use sottomano_toml_config::Config;

use self::channel_level_control::input_glyph;
pub use self::{
    audio_connection::AudioConnection,
    channel_volume::{ChannelVolume, ChannelVolumeMessage},
    pipewire_volume_writes::PipewireCommandLink,
};
use crate::group_indicators::{
    indicator_drawing::readout_view,
    node_tree::{
        AlertDeclaration, GroupState, IndicatorState, NodeAction, NodePlace, NodeStateMessage,
        NodeValue, PanelNode, Presence,
    },
    slider_control::{Action, ControlMessage, SeverityDirection, SliderControl, as_percent},
    subscribed_snapshot::SubscribedSnapshot,
};

const RANGE: RangeInclusive<f32> = 0.0..=100.0;
const SCROLL_STEP: f32 = 5.0;
const SPEAKER_VOLUME_NAME: &str = "Speaker volume";
const MICROPHONE_VOLUME_NAME: &str = "Microphone volume";

pub struct AudioGroup {
    pub audio: SubscribedSnapshot<AudioState>,
    pub window_spectra: Arc<HashMap<i32, WindowSpectrum>>,
    pub command_link: PipewireCommandLink,
    pub audio_connection: AudioConnection,
    pub speaker: ChannelVolume,
    pub microphone: ChannelVolume,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum AudioMessage {
    Connected(Commands),
    Sampled(AudioState),
    Peaks(Peaks),
    WindowSpectra(Arc<HashMap<i32, WindowSpectrum>>),
    Disconnected,
    ConnectFailed(AudioConnectError),
    AudioConnection(NodeStateMessage),
    Speaker(ChannelVolumeMessage),
    Microphone(ChannelVolumeMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for AudioMessage {
    fn from(message: NodeStateMessage) -> Self {
        AudioMessage::State(message)
    }
}

pub(super) fn channel_message(kind: ControlKind, control_message: ControlMessage) -> AudioMessage {
    match kind {
        ControlKind::Sink => AudioMessage::Speaker(ChannelVolumeMessage::Control(control_message)),
        ControlKind::Source => {
            AudioMessage::Microphone(ChannelVolumeMessage::Control(control_message))
        }
    }
}

pub(super) fn resolved_levels(channel: &DefaultChannel) -> Option<&ChannelLevels> {
    match channel {
        DefaultChannel::Resolved(levels) => Some(levels),
        DefaultChannel::Unresolved => None,
    }
}

impl Default for AudioGroup {
    fn default() -> Self {
        let state = GroupState {
            alerting: AlertDeclaration::Declared,
            ..GroupState::from(IndicatorGroupIdentity::sole(IndicatorGroupFamily::Audio))
        };
        let row_state = |name| IndicatorState::from(state.row_key(NodeName::fixed(name)));
        Self {
            audio: SubscribedSnapshot::default(),
            window_spectra: Arc::default(),
            command_link: PipewireCommandLink::Disconnected,
            audio_connection: AudioConnection {
                state: row_state(AudioState::NAME),
            },
            speaker: ChannelVolume {
                kind: ControlKind::Sink,
                slider: SliderControl::new(
                    SPEAKER_VOLUME_NAME,
                    RANGE,
                    Phosphor::SpeakerHigh(Weight::Regular),
                )
                .scroll_step(SCROLL_STEP)
                .relative_scroll()
                .right_click("mute or unmute")
                .readout(|value, _| format!("{}%", as_percent(value)))
                .thresholds(80.0, 95.0, SeverityDirection::HigherWorse)
                .announces_level("Speaker"),
                state: IndicatorState {
                    alerting: AlertDeclaration::Declared,
                    ..row_state(SPEAKER_VOLUME_NAME)
                },
            },
            microphone: ChannelVolume {
                kind: ControlKind::Source,
                slider: SliderControl::new(
                    MICROPHONE_VOLUME_NAME,
                    RANGE,
                    Phosphor::Microphone(Weight::Regular),
                )
                .scroll_step(SCROLL_STEP)
                .relative_scroll()
                .right_click("mute or unmute")
                .readout(|value, _| format!("{}%", as_percent(value)))
                .glyph(input_glyph)
                .thresholds(50.0, 15.0, SeverityDirection::LowerWorse)
                .announces_level("Microphone"),
                state: IndicatorState {
                    alerting: AlertDeclaration::Declared,
                    ..row_state(MICROPHONE_VOLUME_NAME)
                },
            },
            state,
        }
    }
}

impl AudioGroup {
    #[must_use]
    pub fn window_sounds(&self) -> Option<WindowSounds<'_>> {
        self.audio.get().map(|audio_state| WindowSounds {
            states: audio_state.windows.as_ref(),
            spectra: self.window_spectra.as_ref(),
        })
    }

    pub fn toggle_window_mute(&self, pid: i32) -> Task<AudioMessage> {
        self.command_link.toggle_mute(Target::AppStreams(pid))
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, AudioMessage> {
        let glyph = IconGlyph::from(Phosphor::Equalizer(Weight::Regular));
        let size = config.theme.font.icon_size_px;
        match self.speaker.presence(&self.audio) {
            Presence::Listed => glyph.view(size, text_color),
            Presence::Unlisted => {
                status_glyph(glyph, self.speaker.slider.shown_status_look(), size)
            }
        }
    }

    fn headline_view<'node>(&'node self, config: &'node Config) -> Element<'node, AudioMessage> {
        NodeValue::from(&self.audio).view(config, |audio_state| {
            let Some(_) = resolved_levels(&audio_state.sink) else {
                return Space::new().into();
            };
            let slider = &self.speaker.slider;
            match readout_view(
                config,
                &slider.indicator_face(),
                &slider.indicator_readout(config.calendar.locale),
            ) {
                Some(readout) => readout,
                None => Space::new().into(),
            }
        })
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, AudioMessage>> {
        let place = NodePlace::MenuRow(layout);
        let connection = (self.presence_of_audio_connection() == Presence::Listed).then(|| {
            self.audio_connection.state.menu_item(
                self.audio_connection
                    .view(
                        config,
                        clock,
                        PlacedReading {
                            reading: &self.audio,
                            place,
                        },
                    )
                    .map(AudioMessage::AudioConnection),
            )
        });
        let speaker = (self.speaker.presence(&self.audio) == Presence::Listed).then(|| {
            self.speaker.state.menu_item(
                self.speaker
                    .view(
                        config,
                        clock,
                        PlacedReading {
                            reading: &self.audio,
                            place,
                        },
                    )
                    .map(AudioMessage::Speaker),
            )
        });
        let microphone = (self.microphone.presence(&self.audio) == Presence::Listed).then(|| {
            self.microphone.state.menu_item(
                self.microphone
                    .view(
                        config,
                        clock,
                        PlacedReading {
                            reading: &self.audio,
                            place,
                        },
                    )
                    .map(AudioMessage::Microphone),
            )
        });
        connection
            .into_iter()
            .chain(speaker)
            .chain(microphone)
            .collect()
    }

    fn meter(&mut self, peaks: Peaks) {
        self.speaker
            .slider
            .update(ControlMessage::Level(peaks.output));
        self.microphone
            .slider
            .update(ControlMessage::Level(peaks.input));
    }

    fn channel_control(
        &mut self,
        kind: ControlKind,
        control_message: ControlMessage,
    ) -> NodeAction<AudioMessage> {
        let (changed, other) = match kind {
            ControlKind::Sink => (&mut self.speaker, &mut self.microphone),
            ControlKind::Source => (&mut self.microphone, &mut self.speaker),
        };
        let target = kind.target();
        match changed.slider.update(control_message) {
            Action::Opened => {
                other.slider.close();
                NodeAction::None
            }
            Action::Commit(value) => self.command_link.write_volume(kind, target, value).into(),
            Action::Adjust(delta) => self.command_link.nudge_volume(kind, target, delta).into(),
            Action::Right => self.command_link.toggle_mute(target).into(),
            Action::None => NodeAction::None,
        }
    }

    fn raised_levels(&self, config: &Config, clock: Clock) -> NodeAction<AudioMessage> {
        NodeAction::Batch(vec![
            self.speaker
                .state
                .raised(
                    self.speaker.alert(config),
                    &self.speaker.name(),
                    config,
                    clock,
                )
                .map(AudioMessage::Speaker),
            self.microphone
                .state
                .raised(
                    self.microphone.alert(config),
                    &self.microphone.name(),
                    config,
                    clock,
                )
                .map(AudioMessage::Microphone),
        ])
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<AudioMessage> {
        NodeAction::Batch(vec![
            self.audio_connection
                .update(message.clone(), config, clock)
                .map(AudioMessage::AudioConnection),
            self.speaker
                .update(ChannelVolumeMessage::State(message.clone()), config, clock)
                .map(AudioMessage::Speaker),
            self.microphone
                .update(ChannelVolumeMessage::State(message.clone()), config, clock)
                .map(AudioMessage::Microphone),
        ])
    }

    pub(crate) fn presence_of_audio_connection(&self) -> Presence {
        let audio = &self.audio;
        match NodeValue::from(audio) {
            NodeValue::Missing(cause) => cause.presence(),
            NodeValue::Fresh(_) | NodeValue::Stale(_) | NodeValue::Valueless => Presence::Unlisted,
        }
    }
}

impl AudioGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Audio.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        match row {
            name if *name == self.audio_connection.name() => {
                Some(self.audio_connection.hover_card(
                    config,
                    clock,
                    PlacedReading {
                        reading: &self.audio,
                        place: NodePlace::PanelItem,
                    },
                ))
            }
            name if *name == self.speaker.name() => Some(self.speaker.hover_card(
                config,
                clock,
                PlacedReading {
                    reading: &self.audio,
                    place: NodePlace::PanelItem,
                },
            )),
            name if *name == self.microphone.name() => Some(self.microphone.hover_card(
                config,
                clock,
                PlacedReading {
                    reading: &self.audio,
                    place: NodePlace::PanelItem,
                },
            )),
            _ => Some(
                self.gestures(config, NodePlace::PanelItem)
                    .hover_card(Vec::new()),
            ),
        }
    }
}
