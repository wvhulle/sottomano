use std::{borrow::Cow, rc::Rc, sync::Arc};

use corredo::popovers::{MenuRow, MenuRowContent, MenuRowEmphasis};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, row},
};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        DrawPlacement, GestureResponse, NodeAction, NodeGesture, NodeGestures, NodeOpening,
        NodeStateMessage, PanelItem, PanelNode, PinState, Presence,
    },
    slider_control::ControlMessage,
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

impl PanelNode for AudioGroup {
    type Message = AudioMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, AudioMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => self
                .gestures(config, ())
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config))
                        .value(self.headline_view(config))
                        .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let pinned_and_listed = |pin: PinState, presence: Presence| {
                    pin == PinState::Pinned && presence == Presence::Listed
                };
                let headline = (self.state.pin == PinState::Pinned).then(|| {
                    PanelItem::new(self.icon_view(config))
                        .value(self.headline_view(config))
                        .pressed_by(self.gestures(config, ()))
                        .group_view(&self.state, config)
                });
                let connection = pinned_and_listed(
                    self.audio_connection.state.effective_pin(&self.state),
                    self.presence_of_audio_connection(),
                )
                .then(|| {
                    self.audio_connection
                        .view(config, clock, placement, &self.audio, &self.state)
                        .map(AudioMessage::AudioConnection)
                });
                let speaker = pinned_and_listed(
                    self.speaker.state.effective_pin(&self.state),
                    self.speaker.presence(&self.audio),
                )
                .then(|| {
                    self.speaker
                        .view(config, clock, placement, &self.audio, &self.state)
                        .map(AudioMessage::Speaker)
                });
                let microphone = pinned_and_listed(
                    self.microphone.state.effective_pin(&self.state),
                    self.microphone.presence(&self.audio),
                )
                .then(|| {
                    self.microphone
                        .view(config, clock, placement, &self.audio, &self.state)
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
            DrawPlacement::Handle(_) => row![self.icon_view(config), self.headline_view(config)]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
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
        _parent_state: Self::ParentState<'_>,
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
                self.audio.receive_pushed(Ok(Arc::new(audio_state)));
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
                    .receive_pushed(Err(AudioConnectError::Disconnected));
                NodeAction::None
            }
            AudioMessage::ConnectFailed(connect_failure) => {
                self.command_link = PipewireCommandLink::Disconnected;
                self.audio.receive_pushed(Err(connect_failure));
                NodeAction::None
            }
            AudioMessage::AudioConnection(message) => self
                .audio_connection
                .update(message, config, clock, &self.state)
                .map(AudioMessage::AudioConnection),
            AudioMessage::Speaker(ChannelVolumeMessage::Control(control_message)) => {
                self.channel_control(ControlKind::Sink, control_message)
            }
            AudioMessage::Microphone(ChannelVolumeMessage::Control(control_message)) => {
                self.channel_control(ControlKind::Source, control_message)
            }
            AudioMessage::Speaker(message) => self
                .speaker
                .update(message, config, clock, &self.state)
                .map(AudioMessage::Speaker),
            AudioMessage::Microphone(message) => self
                .microphone
                .update(message, config, clock, &self.state)
                .map(AudioMessage::Microphone),
            AudioMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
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
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<AudioMessage> {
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
