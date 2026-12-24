use sottomano_panel_nodes::group_indicators::node_tree::{CardedNode, NodeValue};
use sottomano_surfaces::hover_cards::hover_card_body::shown_hover_card::HoverCard;
use sottomano_system_readings::media_playback_audio::pipewire_audio::AudioGraphSource;
mod audio_connection;
mod audio_device;
mod audio_device_listing;
mod audio_group_node;
mod channel_level_control;
mod channel_volume;
mod pipewire_volume_writes;

use std::ops::RangeInclusive;

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::readout_view,
    node_tree::{
        AlertDeclaration, DrawPlacement, GroupState, IndicatorState, MissingCause, NodeAction,
        NodeStateMessage, PanelNode, Presence, RestoredStates,
    },
    slider_control::{Action, ControlMessage, SeverityDirection, SliderControl, as_percent},
};
pub use sottomano_surfaces::notification_toasts::announced_change::ControlKind;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::engaged_looks::status_glyph,
};
use sottomano_system_readings::{
    Source,
    media_playback_audio::pipewire_audio::{
        AppliedChange, AudioNodeName, ChannelLevels, DefaultChannel, DeviceFlow, Peaks,
        UnchosenDefaults,
    },
};
use sottomano_toml_config::Config;

pub use self::{
    audio_connection::{AudioConnection, presence_of_audio_connection, unchosen_defaults},
    audio_device::{AudioDevice, AudioDeviceMessage},
    channel_volume::{ChannelVolume, ChannelVolumeMessage},
};
use self::{
    channel_level_control::{audio_output_icon, feed, input_glyph},
    pipewire_volume_writes::{nudge_volume, write_volume},
};
use super::audio_session::AudioSession;

const RANGE: RangeInclusive<f32> = 0.0..=100.0;
const SCROLL_STEP: f32 = 5.0;
const SPEAKER_VOLUME_NAME: &str = "Speaker volume";
const MICROPHONE_VOLUME_NAME: &str = "Microphone volume";

pub struct AudioGroup {
    pub audio_connection: AudioConnection,
    pub speaker: ChannelVolume,
    pub microphone: ChannelVolume,
    pub devices: Vec<AudioDevice>,
    pub stored: RestoredStates,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum AudioMessage {
    AudioConnection(NodeStateMessage),
    Speaker(ChannelVolumeMessage),
    Microphone(ChannelVolumeMessage),
    Device(AudioNodeName, AudioDeviceMessage),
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
        DefaultChannel::Listing | DefaultChannel::NoDevice | DefaultChannel::Unchosen => None,
    }
}

impl Default for AudioGroup {
    fn default() -> Self {
        let state = GroupState {
            alerting: AlertDeclaration::Declared,
            ..GroupState::from(IndicatorGroupIdentity::sole(IndicatorGroupFamily::Audio))
        };
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        Self {
            audio_connection: AudioConnection {
                state: row_state(AudioGraphSource::NAME),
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
            devices: Vec::new(),
            stored: RestoredStates::Unrestored,
            state,
        }
    }
}

impl AudioGroup {
    pub fn follow_graph(
        &mut self,
        applied_change: AppliedChange,
        audio: &LatestSourceValue<AudioGraphSource>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<AudioMessage> {
        let Some(graph) = audio.get() else {
            self.meter(Peaks::default());
            self.devices.clear();
            return NodeAction::None;
        };
        self.meter(graph.peaks);
        match applied_change {
            AppliedChange::Measured => NodeAction::None,
            AppliedChange::Restructured => {
                feed(&mut self.speaker.slider, &graph.sink());
                feed(&mut self.microphone.slider, &graph.source());
                self.speaker.slider.set_icon(audio_output_icon(graph));
                self.reconcile_devices(graph);
                self.raised_levels(config, clock)
            }
        }
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        audio: &LatestSourceValue<AudioGraphSource>,
    ) -> Element<'node, AudioMessage> {
        let glyph = IconGlyph::from(Phosphor::Equalizer(Weight::Regular));
        let size = config.theme.font.icon_size_px;
        if unchosen_defaults(audio) != UnchosenDefaults::Neither {
            return status_glyph(glyph, MissingCause::Failed.status_look(), size);
        }
        match self.speaker.presence(audio) {
            Presence::Listed => glyph.view(size, text_color),
            Presence::Unlisted => {
                status_glyph(glyph, self.speaker.slider.shown_status_look(), size)
            }
        }
    }

    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
        audio: &'node LatestSourceValue<AudioGraphSource>,
    ) -> Element<'node, AudioMessage> {
        NodeValue::from(audio).view(config, |audio_state| {
            let Some(_) = resolved_levels(&audio_state.sink()) else {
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
        audio: &'node LatestSourceValue<AudioGraphSource>,
    ) -> Vec<MenuItem<'node, AudioMessage>> {
        let place = DrawPlacement::MenuRow(layout);
        let connection = (presence_of_audio_connection(audio) == Presence::Listed).then(|| {
            self.audio_connection.state.menu_item(
                self.audio_connection
                    .view(config, clock, place, audio, &self.state)
                    .map(AudioMessage::AudioConnection),
                &self.state,
            )
        });
        let speaker = (self.speaker.presence(audio) == Presence::Listed).then(|| {
            self.speaker.state.menu_item(
                self.speaker
                    .view(config, clock, place, audio, &self.state)
                    .map(AudioMessage::Speaker),
                &self.state,
            )
        });
        let microphone = (self.microphone.presence(audio) == Presence::Listed).then(|| {
            self.microphone.state.menu_item(
                self.microphone
                    .view(config, clock, place, audio, &self.state)
                    .map(AudioMessage::Microphone),
                &self.state,
            )
        });
        connection
            .into_iter()
            .chain(speaker)
            .chain(self.device_items(config, clock, layout, audio, DeviceFlow::Output))
            .chain(microphone)
            .chain(self.device_items(config, clock, layout, audio, DeviceFlow::Input))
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
        audio_session: &AudioSession,
    ) -> NodeAction<AudioMessage> {
        let action = match kind {
            ControlKind::Sink => self.speaker.slider.update(control_message),
            ControlKind::Source => self.microphone.slider.update(control_message),
        };
        if let Action::Opened = action {
            match kind {
                ControlKind::Sink => self.microphone.slider.close(),
                ControlKind::Source => self.speaker.slider.close(),
            }
            return NodeAction::None;
        }
        let level_target = kind.target();
        match action {
            Action::Commit(value) => write_volume(audio_session, kind, level_target, value).into(),
            Action::Adjust(delta) => nudge_volume(audio_session, kind, level_target, delta).into(),
            Action::Right => {
                audio_session.toggle_mute(level_target);
                NodeAction::None
            }
            Action::Opened | Action::None => NodeAction::None,
        }
    }

    fn raised_levels(&self, config: &Config, clock: Clock) -> NodeAction<AudioMessage> {
        NodeAction::Batch(vec![
            self.speaker
                .state
                .raised(
                    &self.speaker.alert(config),
                    &self.speaker.name(),
                    config,
                    clock,
                    &self.state,
                )
                .map(AudioMessage::Speaker),
            self.microphone
                .state
                .raised(
                    &self.microphone.alert(config),
                    &self.microphone.name(),
                    config,
                    clock,
                    &self.state,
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
        let fixed_rows = [
            self.audio_connection
                .update(message.clone(), config, clock, &self.state)
                .map(AudioMessage::AudioConnection),
            self.speaker
                .update(
                    ChannelVolumeMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(AudioMessage::Speaker),
            self.microphone
                .update(
                    ChannelVolumeMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(AudioMessage::Microphone),
        ];
        NodeAction::Batch(
            fixed_rows
                .into_iter()
                .chain(self.forward_to_devices(message, config, clock))
                .collect(),
        )
    }
}

impl AudioGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Audio.title())
    }

    #[must_use]
    pub fn card(
        &self,
        config: &Config,
        clock: Clock,
        row: &NodeName,
        audio: &LatestSourceValue<AudioGraphSource>,
    ) -> Option<HoverCard> {
        match row {
            name if *name == self.audio_connection.name() => Some(
                self.audio_connection
                    .hover_card(config, clock, audio, &self.state),
            ),
            name if *name == self.speaker.name() => {
                Some(self.speaker.hover_card(config, clock, audio, &self.state))
            }
            name if *name == self.microphone.name() => {
                Some(
                    self.microphone
                        .hover_card(config, clock, audio, &self.state),
                )
            }
            name => match self.devices.iter().find(|device| device.name == *name) {
                Some(device) => Some(device.hover_card(config, clock, audio, &self.state)),
                None => Some(self.gestures(config, audio).hover_card(Vec::new())),
            },
        }
    }
}
