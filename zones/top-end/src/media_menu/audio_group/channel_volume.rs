use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
    rc::Rc,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::{NodeAlert, ToastSource},
    node_tree::{
        ChildEvent, ChildState, GestureResponse, IndicatorNode, NodeAction, NodeGestures, Presence,
        PressStates, SectionNode,
        panel_node::PanelNode,
        press_states::{PressNode, PressOffer},
    },
    slider_control::{ControlMessage, SliderShownIndicator},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::{
        hover_card_body::{Caption, Section, SectionBody, SectionContent, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_keys::audio_indicators::AudioIndicatorKey,
    notification_toasts::announced_change::ControlKind,
    shell_theme::engaged_looks::status_glyph,
};
use sottomano_system_readings::{
    Source,
    media_playback_audio::pipewire_audio::{AudioGraphSource, DeviceDescription},
};
use sottomano_toml_config::Config;

use super::{
    AudioGroup, AudioIndicatorMessage, AudioInput, channel_level_control::channel_glyph,
    resolved_levels, volume_presence,
};

pub struct ChannelVolume {
    pub state: ChildState,
    pub kind: ControlKind,
    pub sections: BTreeMap<ChannelVolumeSection, SectionNode<ChannelVolume>>,
    pub press_states: PressStates<ChannelVolume, ()>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelVolumeSection {
    Levels,
}

impl From<ControlKind> for ChannelVolume {
    fn from(kind: ControlKind) -> Self {
        Self {
            state: ChildState::default(),
            kind,
            sections: BTreeMap::from([(
                ChannelVolumeSection::Levels,
                SectionNode::<ChannelVolume>::listed(
                    AudioGraphSource::NAME,
                    |node, input, _config, _clock| node.levels_section(input),
                ),
            )]),
            press_states: PressStates {
                current: |_node, _input| PressOffer::Offered(()),
                presses: BTreeMap::from([(
                    (),
                    vec![PressNode {
                        gesture: MouseGesture::Scroll,
                        does: match kind {
                            ControlKind::Sink => "change the output volume",
                            ControlKind::Source => "change the input volume",
                        },
                        respond: |node: &ChannelVolume, (), _input, _config| {
                            let changed = node.changed();
                            GestureResponse::Scrolls(Rc::new(move |delta| {
                                changed(ControlMessage::Scroll(delta))
                            }))
                        },
                    }],
                )]),
            },
        }
    }
}

impl ChannelVolume {
    fn changed(&self) -> impl Fn(ControlMessage) -> AudioIndicatorMessage + 'static {
        let kind = self.kind;
        move |control| AudioIndicatorMessage::VolumeControlled { kind, control }
    }

    fn levels_section(&self, input: AudioInput<'_>) -> Section {
        input.graph.section(|graph| {
            let channel = match self.kind {
                ControlKind::Sink => graph.sink(),
                ControlKind::Source => graph.source(),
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
                    LabeledValue::new(self.kind.label(), input.sliders[self.kind].readout_cell()),
                    LabeledValue::new("State", levels.mute_state.label()),
                ]
                .into_iter()
                .chain(device_entry),
            ))
        })
    }
}

impl Display for ChannelVolume {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self.kind {
            ControlKind::Sink => AudioIndicatorKey::SpeakerVolume,
            ControlKind::Source => AudioIndicatorKey::MicrophoneVolume,
        }
        .fmt(formatter)
    }
}

impl Index<ChannelVolumeSection> for ChannelVolume {
    type Output = SectionNode<ChannelVolume>;

    fn index(&self, section: ChannelVolumeSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ChannelVolume {
    type ChildKey = ChannelVolumeSection;
    type Child = SectionNode<ChannelVolume>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = AudioInput<'parent>;
    type Message = AudioIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = ChannelVolumeSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<AudioGroup> for ChannelVolume {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: AudioInput<'_>, _clock: Clock) -> Presence {
        volume_presence(self.kind, input.graph)
    }

    fn node_glyph(&self) -> IconGlyph {
        channel_glyph(self.kind).into()
    }

    fn icon<'node>(
        &'node self,
        input: AudioInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, AudioIndicatorMessage> {
        let slider = &input.sliders[self.kind];
        status_glyph(
            slider.effective_icon(),
            slider.shown_status_look(config),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: AudioInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, AudioIndicatorMessage> {
        ControlledValue::Uncontrolled(
            input.sliders[self.kind]
                .menu_view(config)
                .map(self.changed()),
        )
    }

    fn pinned_view<'node>(
        &'node self,
        input: AudioInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, AudioIndicatorMessage> {
        let slider = &input.sliders[self.kind];
        slider
            .view(
                config,
                SliderShownIndicator {
                    face: slider.indicator_face(config),
                    readout: slider.indicator_readout(config.calendar.locale),
                },
            )
            .map(self.changed())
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

    fn reading_changed(
        &mut self,
        input: AudioInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<AudioIndicatorMessage>> {
        let slider = &input.sliders[self.kind];
        self.state.raised(
            NodeAlert::new(
                slider.shown_status_look(config),
                ToastSource::Change(slider.change_notice(config)),
            )
            .without_recovery_highlight(),
            self.to_string(),
            config,
            clock,
            input.group_state,
        )
    }
}
