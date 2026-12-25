use std::{borrow::Cow, rc::Rc};

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::{NodeAlert, ToastSource},
    node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
        NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode, Presence, ToastingState,
    },
    slider_control::{ControlMessage, SliderControl, SliderShownIndicator},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        MouseGesture,
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table,
            shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    notification_toasts::announced_change::ControlKind,
    shell_theme::{engaged_looks::status_glyph, menu_row_metrics::menu_metrics},
};
use sottomano_system_readings::media_playback_audio::pipewire_audio::{
    AudioGraphSource, DeviceDescription,
};
use sottomano_toml_config::Config;

use super::resolved_levels;

pub struct ChannelVolume {
    pub kind: ControlKind,
    pub slider: SliderControl,
    pub state: ToastingState,
}

#[derive(Debug, Clone)]
pub enum ChannelVolumeMessage {
    Control(ControlMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ChannelVolumeMessage {
    fn from(message: NodeStateMessage) -> Self {
        ChannelVolumeMessage::State(message)
    }
}

impl ChannelVolume {
    #[must_use]
    pub fn presence(&self, audio: &LatestSourceValue<AudioGraphSource>) -> Presence {
        let Some(audio_state) = audio.get() else {
            return Presence::Unlisted;
        };
        let channel = match self.kind {
            ControlKind::Sink => audio_state.sink(),
            ControlKind::Source => audio_state.source(),
        };
        match resolved_levels(&channel) {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    #[must_use]
    pub fn section(&self, audio: &LatestSourceValue<AudioGraphSource>) -> Section {
        audio.section(|audio_state| {
            let channel = match self.kind {
                ControlKind::Sink => audio_state.sink(),
                ControlKind::Source => audio_state.source(),
            };
            let Some(levels) = resolved_levels(&channel) else {
                return SectionBody {
                    caption: Caption::Uncaptioned,
                    content: SectionContent::Paragraph("no default device".into()),
                };
            };
            let device_entry = match &levels.device {
                DeviceDescription::Described(device) => {
                    vec![LabeledValue::new("Device", device.as_str())]
                }
                DeviceDescription::Undescribed => Vec::new(),
            };
            SectionBody::from(dictionary_table(
                [
                    LabeledValue::new(self.kind.label(), self.slider.readout_cell()),
                    LabeledValue::new("State", levels.mute_state.label()),
                ]
                .into_iter()
                .chain(device_entry),
            ))
        })
    }

    #[must_use]
    pub fn alert(&self, config: &Config) -> NodeAlert<ChannelVolumeMessage> {
        NodeAlert::new(
            self.slider.shown_status_look(config),
            ToastSource::Change(self.slider.change_notice(config)),
        )
        .without_recovery_highlight()
    }

    #[must_use]
    pub fn icon_view<'node>(&self, config: &Config) -> Element<'node, ChannelVolumeMessage> {
        status_glyph(
            self.slider.effective_icon(),
            self.slider.shown_status_look(config),
            config.theme.font.icon_size_px,
        )
    }
}

impl PanelNode for ChannelVolume {
    type Message = ChannelVolumeMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<AudioGraphSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ChannelVolumeMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config))
                        .value(
                            self.slider
                                .menu_view(config)
                                .map(ChannelVolumeMessage::Control),
                        )
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                self.slider
                    .view(
                        config,
                        SliderShownIndicator {
                            face: self.slider.indicator_face(config),
                            readout: self.slider.indicator_readout(config.calendar.locale),
                        },
                    )
                    .map(ChannelVolumeMessage::Control),
            )
            .view(&self.state.indicator, parent_state, config),
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, ChannelVolumeMessage> {
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::Scroll,
                does: Cow::Borrowed(match self.kind {
                    ControlKind::Sink => "change the output volume",
                    ControlKind::Source => "change the from_parent volume",
                }),
                response: GestureResponse::Scrolls(Rc::new(|delta| {
                    ChannelVolumeMessage::Control(ControlMessage::Scroll(delta))
                })),
            }],
        }
    }

    fn update(
        &mut self,
        message: ChannelVolumeMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ChannelVolumeMessage> {
        match message {
            ChannelVolumeMessage::Control(control_message) => {
                self.slider.update(control_message);
                NodeAction::None
            }
            ChannelVolumeMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for ChannelVolume {
    fn name(&self) -> NodeName {
        NodeName::Named(self.slider.name.clone())
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card([self.section(from_parent)])
    }
}
