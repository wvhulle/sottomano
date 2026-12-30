use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
        IndicatorNode, KeyedChildEvent, KeyedGroupMessage, NodeAction, NodeGestures,
        NodeStateMessage, group_state_changed, indicator_state_changed, panel_node::PanelNode,
    },
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::menu_group_keys::SettingsGroupKey,
    notification_toasts::toast_messages::NotificationMessage,
};
use sottomano_system_commands::desktop_notifications::alert_sound_policy::SoundChoice;
use sottomano_toml_config::{
    Config,
    notification_categories::NotificationCategory,
    toast_sound_palette::{SoundVariant, ToastSoundPalette, UrgencyChime},
};

use self::variant_sound::VariantSound;
use crate::settings_menu::{SettingsInput, SettingsMenu, menu_routing::SettingsMenuMessage};

pub mod variant_sound;

#[derive(Debug, Clone)]
pub enum NotificationSoundsMessage {
    Indicator(KeyedChildEvent<SoundVariant, SoundChoice>),
    State(NodeStateMessage),
}

pub struct NotificationSoundsGroup {
    pub indicators: BTreeMap<SoundVariant, Box<dyn IndicatorNode<NotificationSoundsGroup>>>,
    pub family: IndicatorGroupFamily,
    pub discovered_glyph: Phosphor,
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for NotificationSoundsGroup {
    type ChildKey = SoundVariant;
    type Child = dyn IndicatorNode<NotificationSoundsGroup>;
    type ChildMessage = SoundChoice;
    type ChildInput<'parent> = &'parent ToastSoundPalette;
    type Message = NotificationSoundsMessage;

    fn child_keys(&self) -> impl Iterator<Item = SoundVariant> {
        self.indicators.keys().cloned()
    }
}

impl Display for NotificationSoundsGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.family.title())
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
        discovered_glyph: Phosphor,
        variants: impl IntoIterator<Item = SoundVariant>,
    ) -> Self {
        let state = GroupState::default();
        let indicators = variants
            .into_iter()
            .map(|variant| {
                let sound: Box<dyn IndicatorNode<NotificationSoundsGroup>> =
                    Box::new(VariantSound::from(variant.clone()));
                (variant, sound)
            })
            .collect();
        Self {
            indicators,
            family,
            discovered_glyph,
            state,
        }
    }
}

impl GroupNode for NotificationSoundsGroup {
    type Parent = SettingsMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: SettingsInput<'node>) -> &'node ToastSoundPalette {
        &input.config.toast_sounds
    }

    fn node_glyph(&self) -> IconGlyph {
        self.discovered_glyph.into()
    }

    fn headline<'node>(
        &'node self,
        _input: SettingsInput<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: IconGlyph::from(self.discovered_glyph)
                .view(config.theme.font.icon_size_px, text_color),
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &SettingsGroupKey,
        message: NotificationSoundsMessage,
        _input: SettingsInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NotificationSoundsMessage> {
        match message {
            NotificationSoundsMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(sound_choice) => NodeAction::Shell(ShellRequest::Notification(
                    NotificationMessage::PreviewSound(sound_choice),
                )),
                ChildEvent::State(message) => indicator_state_changed(
                    &mut self.indicators,
                    key,
                    message,
                    group_key,
                    &self.state,
                ),
            },
            NotificationSoundsMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: SettingsInput<'_>,
        _config: &Config,
    ) -> Subscription<NotificationSoundsMessage> {
        Subscription::none()
    }
}

impl From<KeyedGroupMessage<SettingsGroupKey, NotificationSoundsMessage>> for SettingsMenuMessage {
    fn from(keyed: KeyedGroupMessage<SettingsGroupKey, NotificationSoundsMessage>) -> Self {
        match keyed.key {
            SettingsGroupKey::UrgencySounds => SettingsMenuMessage::UrgencySounds(keyed.message),
            SettingsGroupKey::CategorySounds => SettingsMenuMessage::CategorySounds(keyed.message),
            _ => unreachable!("only the two sound groups send sound messages"),
        }
    }
}

impl TryFrom<SettingsMenuMessage> for NotificationSoundsMessage {
    type Error = SettingsMenuMessage;

    fn try_from(message: SettingsMenuMessage) -> Result<Self, SettingsMenuMessage> {
        match message {
            SettingsMenuMessage::UrgencySounds(message)
            | SettingsMenuMessage::CategorySounds(message) => Ok(message),
            other => Err(other),
        }
    }
}
