use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
    theming::{secondary_text_color, text_color},
};
use iced::{Alignment, Color, Element, Theme, widget::row};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, GestureResponse, IndicatorNode, NodeGestures, PressNode, PressOffer, PressStates,
    SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    shell_theme::themed_text::secondary_panel_text,
};
use sottomano_system_commands::desktop_notifications::alert_sound_policy::SoundChoice;
use sottomano_system_readings::ShellSource;
use sottomano_toml_config::{
    Config,
    toast_sound_palette::{ResolvedSound, SoundVariant, ToastSoundPalette},
};

use super::NotificationSoundsGroup;

const CONFIGURED_SOUND_TITLE: &str = "Configured sound";

pub enum VariantPlayback {
    Plays(SoundChoice),
    ByUrgency,
}

fn variant_playback(variant: &SoundVariant, palette: &ToastSoundPalette) -> VariantPlayback {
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
) -> Element<'node, SoundChoice> {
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

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VariantSoundSection {
    ConfiguredSound,
}

pub struct VariantSound {
    pub state: ChildState,
    pub variant: SoundVariant,
    pub sections: BTreeMap<VariantSoundSection, SectionNode<VariantSound>>,
    pub press_states: PressStates<VariantSound, ()>,
}

impl ShellSource for VariantSound {}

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
                playback_text(&variant_playback(
                    &variant_sound.variant,
                    &config.toast_sounds,
                )),
            ),
            LabeledValue::new("Sound theme", config.toast_sounds.theme.name.clone()),
            LabeledValue::new("Setting", configuring_setting(&variant_sound.variant)),
        ]),
    ))
}

impl From<SoundVariant> for VariantSound {
    fn from(variant: SoundVariant) -> Self {
        Self {
            state: ChildState::default(),
            variant,
            sections: BTreeMap::from([(
                VariantSoundSection::ConfiguredSound,
                SectionNode::<VariantSound>::listed(
                    CONFIGURED_SOUND_TITLE,
                    |node, _input, config, clock| {
                        Section::shell(
                            CONFIGURED_SOUND_TITLE,
                            node,
                            config,
                            clock,
                            configured_sound_body,
                        )
                    },
                ),
            )]),
            press_states: PressStates {
                current: |node: &VariantSound, palette| match variant_playback(
                    &node.variant,
                    palette,
                ) {
                    VariantPlayback::Plays(_) => PressOffer::Offered(()),
                    VariantPlayback::ByUrgency => PressOffer::Unoffered,
                },
                presses: BTreeMap::from([(
                    (),
                    vec![PressNode {
                        gesture: MouseGesture::LeftClick,
                        does: "preview the sound",
                        respond: |node: &VariantSound, (), palette, _config| {
                            GestureResponse::Sends(match variant_playback(&node.variant, palette) {
                                VariantPlayback::Plays(sound_choice) => sound_choice,
                                VariantPlayback::ByUrgency => SoundChoice::Silent,
                            })
                        },
                    }],
                )]),
            },
        }
    }
}

impl Display for VariantSound {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.variant)
    }
}

impl Index<VariantSoundSection> for VariantSound {
    type Output = SectionNode<VariantSound>;

    fn index(&self, section: VariantSoundSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for VariantSound {
    type ChildKey = VariantSoundSection;
    type Child = SectionNode<VariantSound>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent ToastSoundPalette;
    type Message = SoundChoice;

    fn child_keys(&self) -> impl Iterator<Item = VariantSoundSection> {
        self.sections.keys().copied()
    }
}

impl VariantSound {
    const fn variant_glyph(&self) -> Phosphor {
        match &self.variant {
            SoundVariant::Urgency(_) => Phosphor::Bell(Weight::Regular),
            SoundVariant::Category(_) => Phosphor::Tag(Weight::Regular),
        }
    }
}

impl IndicatorNode<NotificationSoundsGroup> for VariantSound {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        self.variant_glyph().into()
    }

    fn icon<'node>(
        &'node self,
        palette: &'node ToastSoundPalette,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, SoundChoice> {
        let event_glyph = self.variant_glyph();
        let event_color: fn(&Theme) -> Color = match variant_playback(&self.variant, palette) {
            VariantPlayback::Plays(_) => text_color,
            VariantPlayback::ByUrgency => secondary_text_color,
        };
        IconGlyph::from(event_glyph).view(config.theme.font.icon_size_px, event_color)
    }

    fn value<'node>(
        &'node self,
        palette: &'node ToastSoundPalette,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, SoundChoice> {
        ControlledValue::Uncontrolled(sound_value_view(
            &variant_playback(&self.variant, palette),
            config,
        ))
    }

    fn gestures<'node>(
        &'node self,
        input: &'node ToastSoundPalette,
        config: &'node Config,
    ) -> NodeGestures<'node, SoundChoice> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
