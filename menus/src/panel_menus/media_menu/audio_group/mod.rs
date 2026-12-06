use std::{iter::once, marker::PhantomData, rc::Rc};

use sottomano_surfaces::indicator_group_identity::{IndicatorGroupIdentity, NodeName};
pub use sottomano_surfaces::{
    notification_toasts::announced_change::ControlKind, window_list::window_sounds::WindowSounds,
};

use crate::group_indicators::{
    glyph_headline::GlyphHeadline,
    indicator_drawing::NodeIcon,
    panel_node::{
        DynIndicator, ErasedIndicator, ErasedNode, GroupScroll, IndicatorGroup, PanelNode, Refresh,
    },
    slider_control::slider_control_indicator::{SliderIndicator, SliderReadout},
    source_placeholder::SourcePlaceholder,
};

mod channel_level_control;
mod pipewire_volume_writes;

use std::{collections::HashMap, ops::RangeInclusive, sync::Arc};

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    media_playback_audio::pipewire_audio::{
        self, AudioConnectError, AudioEvent, AudioState, ChannelLevels, Commands, DefaultChannel,
        DeviceDescription, Peaks, Target, WindowSpectrum, WindowSpectrumCapture,
    },
};
use sottomano_toml_config::{Config, element_visibility::ElementVisibility};

use self::{
    channel_level_control::{audio_output_icon, feed, input_glyph},
    pipewire_volume_writes::PipewireCommandLink,
};
use crate::group_indicators::{
    slider_control::{Action, ControlMessage, SeverityDirection, SliderControl, as_percent},
    subscribed_snapshot::SubscribedSnapshot,
};

const RANGE: RangeInclusive<f32> = 0.0..=100.0;
const SCROLL_STEP: f32 = 5.0;
const AUDIO_STATE_GLYPH: Phosphor = Phosphor::Waveform(Weight::Regular);

pub struct AudioGroup {
    state: SubscribedSnapshot<AudioState>,
    window_spectra: Arc<HashMap<i32, WindowSpectrum>>,
    command_link: PipewireCommandLink,
    sink_control: SliderControl,
    source_control: SliderControl,
}

impl Default for AudioGroup {
    fn default() -> Self {
        Self {
            state: SubscribedSnapshot::default(),
            window_spectra: Arc::default(),
            command_link: PipewireCommandLink::Disconnected,
            sink_control: SliderControl::new(
                "Speaker volume",
                RANGE,
                Phosphor::SpeakerHigh(Weight::Regular),
            )
            .scroll_step(SCROLL_STEP)
            .relative_scroll()
            .right_click("mute or unmute")
            .readout(|value, _| format!("{}%", as_percent(value)))
            .thresholds(80.0, 95.0, SeverityDirection::HigherWorse)
            .announces_level("Speaker"),
            source_control: SliderControl::new(
                "Microphone volume",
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
        }
    }
}

impl AudioGroup {
    #[must_use]
    pub fn window_sounds(&self) -> Option<WindowSounds<'_>> {
        self.state.get().map(|state| WindowSounds {
            states: state.windows.as_ref(),
            spectra: self.window_spectra.as_ref(),
        })
    }

    pub fn toggle_window_mute(&self, pid: i32) -> Task<AudioMessage> {
        self.command_link.toggle_mute(Target::AppStreams(pid))
    }
}

#[derive(Debug, Clone)]
pub enum AudioMessage {
    Connected(Commands),
    State(AudioState),
    Peaks(Peaks),
    WindowSpectra(Arc<HashMap<i32, WindowSpectrum>>),
    Disconnected,
    ConnectFailed(AudioConnectError),
    Control(ControlKind, ControlMessage),
}

impl AudioGroup {
    pub fn subscription(config: &Config) -> Subscription<AudioMessage> {
        let spectrum_capture = match config.output_windows.audio_waveform {
            ElementVisibility::Shown => WindowSpectrumCapture::Captured,
            ElementVisibility::Hidden => WindowSpectrumCapture::Uncaptured,
        };
        Subscription::run_with(spectrum_capture, pipewire_audio::connection_events).map(|event| {
            match event {
                Some(Ok(AudioEvent::Connected(commands))) => AudioMessage::Connected(commands),
                Some(Ok(AudioEvent::State(state))) => AudioMessage::State(state),
                Some(Ok(AudioEvent::Peaks(peaks))) => AudioMessage::Peaks(peaks),
                Some(Ok(AudioEvent::WindowSpectra(window_spectra))) => {
                    AudioMessage::WindowSpectra(window_spectra)
                }
                Some(Err(failure)) => AudioMessage::ConnectFailed(failure),
                None => AudioMessage::Disconnected,
            }
        })
    }

    pub fn update(&mut self, msg: AudioMessage, clock: Clock) -> Task<AudioMessage> {
        match msg {
            AudioMessage::Connected(commands) => {
                self.command_link = PipewireCommandLink::Connected(commands);
                self.meter(Peaks::default());
                Task::none()
            }
            AudioMessage::WindowSpectra(window_spectra) => {
                self.window_spectra = window_spectra;
                Task::none()
            }
            AudioMessage::Disconnected => {
                self.command_link = PipewireCommandLink::Disconnected;
                self.window_spectra = Arc::default();
                self.state
                    .receive(SnapshotDelivery::SourceUnavailable, clock);
                Task::none()
            }
            AudioMessage::ConnectFailed(failure) => {
                self.command_link = PipewireCommandLink::Disconnected;
                self.state
                    .receive(SnapshotDelivery::live_push(Err(failure)), clock);
                Task::none()
            }
            AudioMessage::State(state) => {
                feed(&mut self.sink_control, &state.sink);
                feed(&mut self.source_control, &state.source);
                self.sink_control.set_icon(audio_output_icon(&state));
                self.state
                    .receive(SnapshotDelivery::live_push(Ok(state)), clock);
                Task::none()
            }
            AudioMessage::Peaks(peaks) => {
                self.meter(peaks);
                Task::none()
            }
            AudioMessage::Control(kind, control_message) => {
                self.update_control(kind, control_message)
            }
        }
    }

    fn meter(&mut self, peaks: Peaks) {
        self.sink_control
            .update(ControlMessage::Level(peaks.output));
        self.source_control
            .update(ControlMessage::Level(peaks.input));
    }

    fn update_control(
        &mut self,
        kind: ControlKind,
        control_message: ControlMessage,
    ) -> Task<AudioMessage> {
        let action = match kind {
            ControlKind::Sink => self.sink_control.update(control_message),
            ControlKind::Source => self.source_control.update(control_message),
        };
        let target = kind.target();
        match action {
            Action::Opened => {
                match kind {
                    ControlKind::Sink => self.source_control.close(),
                    ControlKind::Source => self.sink_control.close(),
                }
                Task::none()
            }
            Action::Commit(value) => self.command_link.write_volume(kind, target, value),
            Action::Adjust(delta) => self.command_link.nudge_volume(kind, target, delta),
            Action::Right => self.command_link.toggle_mute(target),
            Action::None => Task::none(),
        }
    }

    fn channel_level_sections(&self, kind: ControlKind, control: &SliderControl) -> Vec<Section> {
        let Some(sample) = self.state.get().and_then(|state| match kind {
            ControlKind::Sink => resolved_levels(&state.sink),
            ControlKind::Source => resolved_levels(&state.source),
        }) else {
            return Vec::new();
        };
        let mut level_entries = vec![
            LabeledValue::new(kind.label(), control.readout_cell()),
            LabeledValue::new("State", sample.mute_state.label()),
        ];
        if let DeviceDescription::Described(device) = &sample.device {
            level_entries.push(LabeledValue::new("Device", device.as_str()));
        }
        self.state
            .hover_card_with(vec![Section::new("Level", dictionary_table(level_entries))])
    }

    pub fn group_collapsed(&mut self) {
        self.close_sliders();
    }

    fn close_sliders(&mut self) {
        self.sink_control.close();
        self.source_control.close();
    }
}

pub(super) fn resolved_levels(channel: &DefaultChannel) -> Option<&ChannelLevels> {
    match channel {
        DefaultChannel::Resolved(levels) => Some(levels),
        DefaultChannel::Unresolved => None,
    }
}

impl AudioGroup {
    fn channel_volume(&self, kind: ControlKind) -> ErasedNode<'_> {
        let control = match kind {
            ControlKind::Sink => &self.sink_control,
            ControlKind::Source => &self.source_control,
        };
        ErasedIndicator(SliderIndicator {
            slider: control,
            on_control: move |message| AudioMessage::Control(kind, message),
            describe: move |slider| self.channel_level_sections(kind, slider),
        })
        .into()
    }
}

impl<'model> PanelNode<'model> for &'model AudioGroup {
    type Message = AudioMessage;
    type Interaction = AudioMessage;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Audio.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Equalizer(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let audio = *self;
        let placeholder = ErasedIndicator(SourcePlaceholder {
            snapshot: &audio.state,
            glyph: AUDIO_STATE_GLYPH.into(),
            refresh: Refresh::Unrefreshable,
            source: PhantomData,
        })
        .into();
        let Some(state) = audio.state.get() else {
            return vec![placeholder];
        };
        once(placeholder)
            .chain(resolved_levels(&state.sink).map(|_| audio.channel_volume(ControlKind::Sink)))
            .chain(
                resolved_levels(&state.source).map(|_| audio.channel_volume(ControlKind::Source)),
            )
            .collect()
    }
}

impl<'model> IndicatorGroup<'model> for &'model AudioGroup {
    type Headline = Box<dyn DynIndicator<'model> + 'model>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::Audio)
    }

    fn headline(&self) -> Box<dyn DynIndicator<'model> + 'model> {
        match self
            .state
            .get()
            .and_then(|state| resolved_levels(&state.sink))
        {
            Some(_) => ErasedIndicator(SliderReadout {
                slider: &self.sink_control,
            })
            .into(),
            None => ErasedIndicator(GlyphHeadline {
                name: NodeName::fixed(IndicatorGroupFamily::Audio.title()),
                status: self.sink_control.shown_status_look(),
            })
            .into(),
        }
    }

    fn scroll(&self) -> GroupScroll<'model, AudioMessage> {
        match self
            .state
            .get()
            .and_then(|state| resolved_levels(&state.sink))
        {
            Some(_) => GroupScroll::Forwarded {
                does: "change the output volume",
                on_scroll: Rc::new(|delta| {
                    AudioMessage::Control(ControlKind::Sink, ControlMessage::Scroll(delta))
                }),
            },
            None => GroupScroll::NotForwarded,
        }
    }
}
