use std::{borrow::Cow, rc::Rc};

use corredo::popovers::{MenuRow, MenuRowContent};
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
    background_runtime::clock::Clock,
    hover_cards::{MouseGesture, latest_source_value::LatestSourceValue},
    notification_toasts::announced_change::ControlKind,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::media_playback_audio::pipewire_audio::AudioGraphSource;
use sottomano_toml_config::Config;

use super::{
    AudioDeviceMessage, AudioGroup, AudioMessage, ChannelVolumeMessage,
    audio_device_listing::device_message, channel_message, presence_of_audio_connection,
};
use crate::media_menu::audio_session::AudioSession;

impl PanelNode for AudioGroup {
    type Message = AudioMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<AudioGraphSource>;
    type ParentState<'parent> = &'parent AudioSession;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        audio: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, AudioMessage> {
        match placement {
            DrawPlacement::GroupRow(layout) | DrawPlacement::IndicatorRow(layout) => self
                .gestures(config, audio)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config, audio))
                        .value(self.headline_view(config, audio))
                        .toggles(
                            self.state
                                .toggles(config, [&self.speaker.state, &self.microphone.state]),
                        ),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let pinned_and_listed = |pin: PinState, presence: Presence| {
                    pin == PinState::Pinned && presence == Presence::Listed
                };
                let headline = (self.state.pin == PinState::Pinned).then(|| {
                    PanelItem::new(self.icon_view(config, audio))
                        .value(self.headline_view(config, audio))
                        .pressed_by(self.gestures(config, audio))
                        .group_view(&self.state, config)
                });
                let connection = pinned_and_listed(
                    self.audio_connection.state.effective_pin(&self.state),
                    presence_of_audio_connection(audio),
                )
                .then(|| {
                    self.audio_connection
                        .view(config, clock, placement, audio, &self.state)
                        .map(AudioMessage::AudioConnection)
                });
                let speaker = pinned_and_listed(
                    self.speaker.state.indicator.effective_pin(&self.state),
                    self.speaker.presence(audio),
                )
                .then(|| {
                    self.speaker
                        .view(config, clock, placement, audio, &self.state)
                        .map(AudioMessage::Speaker)
                });
                let microphone = pinned_and_listed(
                    self.microphone.state.indicator.effective_pin(&self.state),
                    self.microphone.presence(audio),
                )
                .then(|| {
                    self.microphone
                        .view(config, clock, placement, audio, &self.state)
                        .map(AudioMessage::Microphone)
                });
                Row::with_children(
                    headline
                        .into_iter()
                        .chain(connection)
                        .chain(speaker)
                        .chain(microphone)
                        .chain(self.pinned_device_views(config, clock, audio)),
                )
                .align_y(Alignment::Center)
                .into()
            }
            DrawPlacement::Handle(_) => row![
                self.icon_view(config, audio),
                self.headline_view(config, audio)
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        audio: Self::FromParent<'node>,
    ) -> NodeGestures<'node, AudioMessage> {
        match self.speaker.presence(audio) {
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
        audio_session: Self::ParentState<'_>,
    ) -> NodeAction<AudioMessage> {
        match message {
            AudioMessage::AudioConnection(message) => self
                .audio_connection
                .update(message, config, clock, &self.state)
                .map(AudioMessage::AudioConnection),
            AudioMessage::Speaker(ChannelVolumeMessage::Control(control_message)) => self
                .channel_control(
                    ControlKind::Sink,
                    control_message,
                    audio_session,
                    config.sliders.scroll_step,
                ),
            AudioMessage::Microphone(ChannelVolumeMessage::Control(control_message)) => self
                .channel_control(
                    ControlKind::Source,
                    control_message,
                    audio_session,
                    config.sliders.scroll_step,
                ),
            AudioMessage::Speaker(message) => self
                .speaker
                .update(message, config, clock, &self.state)
                .map(AudioMessage::Speaker),
            AudioMessage::Microphone(message) => self
                .microphone
                .update(message, config, clock, &self.state)
                .map(AudioMessage::Microphone),
            AudioMessage::Device(node_name, AudioDeviceMessage::MakeDefault) => {
                let Some(device) = self
                    .devices
                    .iter()
                    .find(|device| device.node_name == node_name)
                else {
                    return NodeAction::None;
                };
                audio_session.choose_default(device.flow, node_name);
                NodeAction::None
            }
            AudioMessage::Device(node_name, message) => {
                let Some(device) = self
                    .devices
                    .iter_mut()
                    .find(|device| device.node_name == node_name)
                else {
                    return NodeAction::None;
                };
                device
                    .update(message, config, clock, &self.state)
                    .map(device_message(node_name))
            }
            AudioMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.stored.update(&message);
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
        _config: &Config,
        _audio_session: Self::ParentState<'_>,
    ) -> Subscription<AudioMessage> {
        Subscription::none()
    }
}
