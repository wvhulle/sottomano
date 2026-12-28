use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
        IndicatorNode, KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage,
        panel_node::PanelNode,
    },
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    notification_toasts::toast_messages::NotificationMessage,
};
use sottomano_system_commands::desktop_notifications::alert_sound_policy::SoundChoice;
use sottomano_toml_config::{
    Config,
    notification_categories::NotificationCategory,
    toast_sound_palette::{SoundVariant, ToastSoundPalette, UrgencyChime},
};

use self::variant_sound::VariantSound;

pub mod variant_sound;

#[derive(Debug, Clone)]
pub enum NotificationSoundsMessage {
    Indicator(KeyedChildEvent<SoundVariant, SoundChoice>),
    State(NodeStateMessage),
}

pub struct NotificationSoundsGroup {
    pub indicators: ChildNodes<NotificationSoundsGroup>,
    pub group_glyph: Phosphor,
    pub state: GroupState,
}

impl From<KeyedChildEvent<SoundVariant, SoundChoice>> for NotificationSoundsMessage {
    fn from(event: KeyedChildEvent<SoundVariant, SoundChoice>) -> Self {
        NotificationSoundsMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for NotificationSoundsMessage {
    fn from(message: NodeStateMessage) -> Self {
        NotificationSoundsMessage::State(message)
    }
}

impl Index<SoundVariant> for NotificationSoundsGroup {
    type Output = dyn IndicatorNode<NotificationSoundsGroup>;

    fn index(&self, key: SoundVariant) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for NotificationSoundsGroup {
    type ChildKey = SoundVariant;
    type Child = dyn IndicatorNode<NotificationSoundsGroup>;
    type ChildMessage = SoundChoice;
    type ChildInput<'parent> = &'parent ToastSoundPalette;
    type Message = NotificationSoundsMessage;

    fn child_keys(&self) -> impl Iterator<Item = SoundVariant> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for NotificationSoundsGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.state.key.family.title())
    }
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
        let state = GroupState::from(IndicatorGroupKey::sole(family));
        let indicators = variants
            .into_iter()
            .fold(ChildNodes::default(), |indicators, variant| {
                indicators.quiet(&state, variant.clone(), VariantSound::from(variant))
            });
        Self {
            indicators,
            group_glyph,
            state,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, NotificationSoundsMessage>> {
        self.indicators
            .menu_rows(&config.toast_sounds, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, NotificationSoundsMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(self.group_glyph)
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            &config.toast_sounds,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        self.indicators
            .named_card(row, &config.toast_sounds, config, clock)
    }

    pub fn update(
        &mut self,
        message: NotificationSoundsMessage,
    ) -> NodeAction<NotificationSoundsMessage> {
        match message {
            NotificationSoundsMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(sound_choice) => NodeAction::Shell(ShellRequest::Notification(
                    NotificationMessage::PreviewSound(sound_choice),
                )),
                ChildEvent::State(message) => {
                    self.indicators
                        .child_state_changed(key, message, &self.state)
                }
            },
            NotificationSoundsMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }
}
