pub mod variant_sound;

use std::borrow::Cow;

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelNode,
    },
    setting_rows::pinned_view,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
};
use sottomano_toml_config::{
    Config,
    notification_categories::NotificationCategory,
    toast_sound_palette::{SoundVariant, UrgencyChime},
};

use self::variant_sound::{VariantSound, VariantSoundMessage};
use crate::settings_menu::settings_group_header::{settings_group_header, settings_panel_strip};

#[derive(Debug, Clone)]
pub enum NotificationSoundsMessage {
    VariantSound {
        variant: SoundVariant,
        message: VariantSoundMessage,
    },
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for NotificationSoundsMessage {
    fn from(message: NodeStateMessage) -> Self {
        NotificationSoundsMessage::State(message)
    }
}

pub struct NotificationSoundsGroup {
    pub variant_sounds: Vec<VariantSound>,
    pub group_glyph: Phosphor,
    pub state: GroupState,
}

impl NotificationSoundsGroup {
    #[must_use]
    pub fn urgency_chimes() -> Self {
        Self::listing(
            IndicatorGroupFamily::UrgencySounds,
            Phosphor::Bell(Weight::Regular),
            [
                UrgencyChime::Critical,
                UrgencyChime::Warning,
                UrgencyChime::Question,
                UrgencyChime::Plain,
                UrgencyChime::Quiet,
            ]
            .into_iter()
            .map(SoundVariant::Urgency),
        )
    }

    #[must_use]
    pub fn categories() -> Self {
        Self::listing(
            IndicatorGroupFamily::CategorySounds,
            Phosphor::Tag(Weight::Regular),
            NotificationCategory::all_named().map(SoundVariant::Category),
        )
    }

    fn listing(
        family: IndicatorGroupFamily,
        group_glyph: Phosphor,
        variants: impl IntoIterator<Item = SoundVariant>,
    ) -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(family));
        let variant_sounds = variants
            .into_iter()
            .map(|variant| VariantSound {
                state: IndicatorState::from(
                    state.row_key(&NodeName::Named(Cow::Owned(variant.to_string()))),
                ),
                variant,
            })
            .collect();
        Self {
            variant_sounds,
            group_glyph,
            state,
        }
    }
}

fn variant_message(
    variant: &SoundVariant,
) -> impl Fn(VariantSoundMessage) -> NotificationSoundsMessage + Clone + Send + use<> {
    let variant = variant.clone();
    move |message| NotificationSoundsMessage::VariantSound {
        variant: variant.clone(),
        message,
    }
}

impl NotificationSoundsGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(self.state.identity.family.title())
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, NotificationSoundsMessage>> {
        self.variant_sounds
            .iter()
            .map(|variant_sound| {
                variant_sound.state.menu_item(
                    variant_sound
                        .view(
                            config,
                            clock,
                            DrawPlacement::MenuRow(layout),
                            (),
                            &self.state,
                        )
                        .map(variant_message(&variant_sound.variant)),
                    &self.state,
                )
            })
            .collect()
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> Option<HoverCard> {
        let variant_sound = self
            .variant_sounds
            .iter()
            .find(|variant_sound| variant_sound.name() == *row)?;
        Some(variant_sound.hover_card(config, clock, (), &self.state))
    }

    fn pinned_rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
    ) -> Vec<Element<'node, NotificationSoundsMessage>> {
        self.variant_sounds
            .iter()
            .flat_map(|variant_sound| {
                pinned_view(variant_sound.state.effective_pin(&self.state), || {
                    variant_sound
                        .view(config, clock, DrawPlacement::PanelItem, (), &self.state)
                        .map(variant_message(&variant_sound.variant))
                })
            })
            .collect()
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<NotificationSoundsMessage> {
        let group_state = &self.state;
        NodeAction::Batch(
            self.variant_sounds
                .iter_mut()
                .map(|variant_sound| {
                    let lift = variant_message(&variant_sound.variant);
                    variant_sound
                        .update(
                            VariantSoundMessage::State(message.clone()),
                            config,
                            clock,
                            group_state,
                        )
                        .map(lift)
                })
                .collect(),
        )
    }
}

impl PanelNode for NotificationSoundsGroup {
    type Message = NotificationSoundsMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NotificationSoundsMessage> {
        let group_glyph = self.group_glyph;
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => {
                settings_group_header(
                    config,
                    layout,
                    &self.name(),
                    group_glyph.into(),
                    self.state.toggles(config, []),
                )
            }
            DrawPlacement::PanelItem => settings_panel_strip(
                config,
                group_glyph.into(),
                &self.state,
                self.pinned_rows_view(config, clock),
            ),
            DrawPlacement::Handle(_) => {
                IconGlyph::from(group_glyph).view(config.theme.font.icon_size_px, text_color)
            }
        }
    }

    fn update(
        &mut self,
        message: NotificationSoundsMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NotificationSoundsMessage> {
        match message {
            NotificationSoundsMessage::VariantSound { variant, message } => {
                let group_state = &self.state;
                let Some(variant_sound) = self
                    .variant_sounds
                    .iter_mut()
                    .find(|variant_sound| variant_sound.variant == variant)
                else {
                    return NodeAction::None;
                };
                variant_sound
                    .update(message, config, clock, group_state)
                    .map(variant_message(&variant))
            }
            NotificationSoundsMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            NotificationSoundsMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }
}
