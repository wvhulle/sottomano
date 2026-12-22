use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
    theming::{secondary_text_color, text_color},
};
use iced::{Alignment, Color, Element, Theme, widget::row};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
        NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
    },
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table, shown_hover_card::HoverCard},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    notification_toasts::toast_messages::NotificationMessage,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::secondary_panel_text},
};
use sottomano_system_commands::desktop_notifications::alert_sound_policy::SoundChoice;
use sottomano_system_readings::ShellSource;
use sottomano_toml_config::{
    Config,
    toast_sound_palette::{ResolvedSound, SoundVariant},
};

pub enum VariantPlayback {
    Plays(SoundChoice),
    ByUrgency,
}

fn variant_playback(variant: &SoundVariant, config: &Config) -> VariantPlayback {
    let palette = &config.toast_sounds;
    match variant {
        SoundVariant::Urgency(urgency) => VariantPlayback::Plays(SoundChoice::Play(
            palette.urgency_file(*urgency).to_path_buf(),
        )),
        SoundVariant::Category(category) => match palette.category_sounds.get(category) {
            Some(ResolvedSound::File(sound_file)) => {
                VariantPlayback::Plays(SoundChoice::Play(sound_file.clone()))
            }
            Some(ResolvedSound::Silent) => VariantPlayback::Plays(SoundChoice::Silent),
            None => VariantPlayback::ByUrgency,
        },
    }
}

fn playback_text(playback: &VariantPlayback) -> String {
    match playback {
        VariantPlayback::Plays(sound_choice) => sound_choice.to_string(),
        VariantPlayback::ByUrgency => "by urgency".to_owned(),
    }
}

fn sound_value_view<'node>(
    playback: &VariantPlayback,
    config: &'node Config,
) -> Element<'node, VariantSoundMessage> {
    let font = &config.theme.font;
    let speaker_view = |speaker_glyph: Phosphor| {
        IconGlyph::from(speaker_glyph).view(font.small_text_size_px, secondary_text_color)
    };
    match playback {
        VariantPlayback::Plays(SoundChoice::Silent) => row![
            speaker_view(Phosphor::SpeakerX(Weight::Regular)),
            secondary_panel_text(font, "silent"),
        ]
        .spacing(config.theme.spacing.item_gap)
        .align_y(Alignment::Center)
        .into(),
        VariantPlayback::Plays(
            sound_choice @ (SoundChoice::Play(_) | SoundChoice::Unplayable(_)),
        ) => row![
            speaker_view(Phosphor::SpeakerHigh(Weight::Regular)),
            secondary_panel_text(&config.theme.monospace_font, sound_choice.to_string()),
        ]
        .spacing(config.theme.spacing.item_gap)
        .align_y(Alignment::Center)
        .into(),
        VariantPlayback::ByUrgency => secondary_panel_text(font, "by urgency").into(),
    }
}

fn configuring_setting(variant: &SoundVariant) -> String {
    match variant {
        SoundVariant::Urgency(_) => "notification_toasts.sound_theme".to_owned(),
        SoundVariant::Category(category) => {
            format!("notification_toasts.category_sounds.\"{category}\"")
        }
    }
}

pub struct VariantSound {
    pub variant: SoundVariant,
    pub state: IndicatorState,
}

impl ShellSource for VariantSound {}

#[derive(Debug, Clone)]
pub enum VariantSoundMessage {
    Preview(SoundChoice),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for VariantSoundMessage {
    fn from(message: NodeStateMessage) -> Self {
        VariantSoundMessage::State(message)
    }
}

fn configured_sound_body(
    variant_sound: &VariantSound,
    config: &Config,
    _clock: Clock,
) -> SectionBody {
    let category_hint = match &variant_sound.variant {
        SoundVariant::Urgency(_) => Vec::new(),
        SoundVariant::Category(category) => {
            vec![LabeledValue::new("Category hint", category.to_string())]
        }
    };
    SectionBody::from(dictionary_table(
        [LabeledValue::new(
            "Event",
            variant_sound.variant.to_string(),
        )]
        .into_iter()
        .chain(category_hint)
        .chain([
            LabeledValue::new(
                "Sound name",
                playback_text(&variant_playback(&variant_sound.variant, config)),
            ),
            LabeledValue::new("Sound theme", config.toast_sounds.theme.name.clone()),
            LabeledValue::new("Setting", configuring_setting(&variant_sound.variant)),
        ]),
    ))
}

impl PanelNode for VariantSound {
    type Message = VariantSoundMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, VariantSoundMessage> {
        let playback = variant_playback(&self.variant, config);
        let event_glyph = match &self.variant {
            SoundVariant::Urgency(_) => Phosphor::Bell(Weight::Regular),
            SoundVariant::Category(_) => Phosphor::Tag(Weight::Regular),
        };
        let event_color: fn(&Theme) -> Color = match &playback {
            VariantPlayback::Plays(_) => text_color,
            VariantPlayback::ByUrgency => secondary_text_color,
        };
        let icon_size_px = config.theme.font.icon_size_px;
        let icon_view = move || IconGlyph::from(event_glyph).view(icon_size_px, event_color);
        let value_view = || sound_value_view(&playback, config);
        let gestures = self.gestures(config, from_parent);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => gestures
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| icon_view())
                        .value(value_view())
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view())
                .value(value_view())
                .pressed_by(gestures)
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(),
        }
    }

    fn gestures<'node>(
        &'node self,
        config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, VariantSoundMessage> {
        let VariantPlayback::Plays(sound_choice) = variant_playback(&self.variant, config) else {
            return NodeGestures::default();
        };
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: Cow::Borrowed("preview the sound"),
                response: GestureResponse::Sends(VariantSoundMessage::Preview(sound_choice)),
            }],
        }
    }

    fn update(
        &mut self,
        message: VariantSoundMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<VariantSoundMessage> {
        match message {
            VariantSoundMessage::Preview(sound_choice) => NodeAction::Shell(
                ShellRequest::Notification(NotificationMessage::PreviewSound(sound_choice)),
            ),
            VariantSoundMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for VariantSound {
    fn name(&self) -> NodeName {
        NodeName::Named(Cow::Owned(self.variant.to_string()))
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card([Section::shell(
                "Configured sound",
                self,
                config,
                clock,
                configured_sound_body,
            )])
    }
}
