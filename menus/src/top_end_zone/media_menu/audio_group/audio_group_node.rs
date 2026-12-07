use std::{borrow::Cow, rc::Rc, sync::Arc};

use corredo::popovers::{MenuRow, MenuRowContent, MenuRowEmphasis};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::MouseGesture,
    notification_toasts::announced_change::ControlKind,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::media_playback_audio::pipewire_audio::{
    self, AudioConnectError, AudioEvent, Peaks, WindowSpectrumCapture,
};
use sottomano_toml_config::{Config, element_visibility::ElementVisibility};

use super::{
    AudioGroup, AudioMessage, ChannelVolumeMessage, PipewireCommandLink,
    channel_level_control::{audio_output_icon, feed},
    channel_message,
};
use crate::group_indicators::{
    node_tree::{
        GestureResponse, NodeAction, NodeGesture, NodeGestures, NodeOpening, NodePlace,
        NodeStateMessage, PanelItem, PanelNode, PinState, PlacedReading, Presence,
    },
    slider_control::ControlMessage,
};

impl PanelNode for AudioGroup {
    type Message = AudioMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, AudioMessage> {
        match place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => self
                .gestures(config, place)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config))
                        .value(self.headline_view(config))
                        .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => {
                let pinned_and_listed = |pin: PinState, presence: Presence| {
                    pin == PinState::Pinned && presence == Presence::Listed
                };
                let headline = (self.state.pin == PinState::Pinned).then(|| {
                    PanelItem::new(self.icon_view(config))
                        .value(self.headline_view(config))
                        .pressed_by(self.gestures(config, place))
                        .group_view(&self.state, config)
                });
                let connection = pinned_and_listed(
                    self.audio_connection.state.effective_pin(),
                    self.presence_of_audio_connection(),
                )
                .then(|| {
                    self.audio_connection
                        .view(
                            config,
                            clock,
                            PlacedReading {
                                reading: &self.audio,
                                place,
                            },
                        )
                        .map(AudioMessage::AudioConnection)
                });
                let speaker = pinned_and_listed(
                    self.speaker.state.effective_pin(),
                    self.speaker.presence(&self.audio),
                )
                .then(|| {
                    self.speaker
                        .view(
                            config,
                            clock,
                            PlacedReading {
                                reading: &self.audio,
                                place,
                            },
                        )
                        .map(AudioMessage::Speaker)
                });
                let microphone = pinned_and_listed(
                    self.microphone.state.effective_pin(),
                    self.microphone.presence(&self.audio),
                )
                .then(|| {
                    self.microphone
                        .view(
                            config,
                            clock,
                            PlacedReading {
                                reading: &self.audio,
                                place,
                            },
                        )
                        .map(AudioMessage::Microphone)
                });
                Row::with_children(
                    headline
                        .into_iter()
                        .chain(connection)
                        .chain(speaker)
                        .chain(microphone),
                )
                .align_y(Alignment::Center)
                .into()
            }
            NodePlace::Handle(_) => row![self.icon_view(config), self.headline_view(config)]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _place: NodePlace,
    ) -> NodeGestures<'node, AudioMessage> {
        match self.speaker.presence(&self.audio) {
            Presence::Listed => NodeGestures {
                gestures: vec![NodeGesture {
                    gesture: MouseGesture::Scroll,
                    does: Cow::Borrowed("change the output volume"),
                    response: GestureResponse::Scrolls(Rc::new(|delta| {
                        channel_message(ControlKind::Sink, ControlMessage::Scroll(delta))
                    })),
                }],
            },
            Presence::Unlisted => NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        message: AudioMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<AudioMessage> {
        match message {
            AudioMessage::Connected(commands) => {
                self.command_link = PipewireCommandLink::Connected(commands);
                self.meter(Peaks::default());
                NodeAction::None
            }
            AudioMessage::Sampled(audio_state) => {
                feed(&mut self.speaker.slider, &audio_state.sink);
                feed(&mut self.microphone.slider, &audio_state.source);
                self.speaker
                    .slider
                    .set_icon(audio_output_icon(&audio_state));
                self.audio.receive(Ok(audio_state), clock);
                self.raised_levels(config, clock)
            }
            AudioMessage::Peaks(peaks) => {
                self.meter(peaks);
                NodeAction::None
            }
            AudioMessage::WindowSpectra(window_spectra) => {
                self.window_spectra = window_spectra;
                NodeAction::None
            }
            AudioMessage::Disconnected => {
                self.command_link = PipewireCommandLink::Disconnected;
                self.window_spectra = Arc::default();
                self.audio
                    .receive(Err(AudioConnectError::Disconnected), clock);
                NodeAction::None
            }
            AudioMessage::ConnectFailed(connect_failure) => {
                self.command_link = PipewireCommandLink::Disconnected;
                self.audio.receive(Err(connect_failure), clock);
                NodeAction::None
            }
            AudioMessage::AudioConnection(message) => self
                .audio_connection
                .update(message, config, clock)
                .map(AudioMessage::AudioConnection),
            AudioMessage::Speaker(ChannelVolumeMessage::Control(control_message)) => {
                self.channel_control(ControlKind::Sink, control_message)
            }
            AudioMessage::Microphone(ChannelVolumeMessage::Control(control_message)) => {
                self.channel_control(ControlKind::Source, control_message)
            }
            AudioMessage::Speaker(message) => self
                .speaker
                .update(message, config, clock)
                .map(AudioMessage::Speaker),
            AudioMessage::Microphone(message) => self
                .microphone
                .update(message, config, clock)
                .map(AudioMessage::Microphone),
            AudioMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            AudioMessage::State(message) => {
                let opening_before = self.state.opening();
                let changed = self.state.update(message);
                if opening_before == NodeOpening::Opened
                    && self.state.opening() == NodeOpening::Closed
                {
                    self.speaker.slider.close();
                    self.microphone.slider.close();
                }
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.forward_to_rows(&inherit, config, clock)])
            }
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<AudioMessage> {
        let spectrum_capture = match config.output_windows.audio_waveform {
            ElementVisibility::Shown => WindowSpectrumCapture::Captured,
            ElementVisibility::Hidden => WindowSpectrumCapture::Uncaptured,
        };
        Subscription::run_with(spectrum_capture, pipewire_audio::connection_events).map(|event| {
            match event {
                Some(Ok(AudioEvent::Connected(commands))) => AudioMessage::Connected(commands),
                Some(Ok(AudioEvent::State(audio_state))) => AudioMessage::Sampled(audio_state),
                Some(Ok(AudioEvent::Peaks(peaks))) => AudioMessage::Peaks(peaks),
                Some(Ok(AudioEvent::WindowSpectra(window_spectra))) => {
                    AudioMessage::WindowSpectra(window_spectra)
                }
                Some(Err(connect_failure)) => AudioMessage::ConnectFailed(connect_failure),
                None => AudioMessage::Disconnected,
            }
        })
    }
}
