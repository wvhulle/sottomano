use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{
            ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
            IndicatorNode, KeyedChildEvent, KeyedGroupMessage, Liveness, NodeAction, NodeGestures,
            NodeStateMessage, Presence, group_state_changed, indicator_state_changed,
            panel_node::PanelNode,
        },
        toggle_control::{SwitchPosition, SwitchPresses},
    },
    layer_appearance_controls::{
        AppearanceMessage, LayerAppearanceControls, layer_indicators::layer_indicators,
    },
    menu_update::ShellRequest,
    setting_indicators::{
        SettingMessage,
        setting_switch::{SettingSwitch, SwitchReading},
    },
};
pub use sottomano_surfaces::notification_toasts::toast_preferences::ToastArrangement;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::notification_popup_indicators::NotificationPopupIndicatorKey,
    menu_handles::menu_group_keys::SettingsGroupKey,
    notification_toasts::toast_messages::{NotificationMessage, ToastPreferenceMessage},
};
use sottomano_toml_config::Config;

use crate::settings_menu::{SettingsInput, SettingsMenu, menu_routing::SettingsMenuMessage};

#[derive(Debug, Clone)]
pub enum NotificationPopupsMessage {
    Appearance(AppearanceMessage),
    Indicator(KeyedChildEvent<NotificationPopupIndicatorKey, SettingMessage>),
    State(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct NotificationPopupsInput<'parent> {
    pub layer: &'parent LayerAppearanceControls,
    pub toast_arrangement: ToastArrangement,
}

impl<'parent> From<NotificationPopupsInput<'parent>> for &'parent LayerAppearanceControls {
    fn from(input: NotificationPopupsInput<'parent>) -> Self {
        input.layer
    }
}

pub struct NotificationPopupsGroup {
    pub indicators:
        BTreeMap<NotificationPopupIndicatorKey, Box<dyn IndicatorNode<NotificationPopupsGroup>>>,
    pub state: GroupState,
}

impl Default for NotificationPopupsGroup {
    fn default() -> Self {
        let state = GroupState::default();
        let mut indicators = layer_indicators::<NotificationPopupsGroup>(|_input| Presence::Listed);
        let group_indicators: [(
            NotificationPopupIndicatorKey,
            Box<dyn IndicatorNode<NotificationPopupsGroup>>,
        ); 1] = [(
            NotificationPopupIndicatorKey::ToastLayout,
            Box::new(SettingSwitch::<NotificationPopupsGroup>::new(
                NotificationPopupIndicatorKey::ToastLayout.title(),
                |position| match position {
                    SwitchPosition::On => Phosphor::TextAlignCenter(Weight::Regular),
                    SwitchPosition::Off => Phosphor::TextAlignRight(Weight::Regular),
                },
                SwitchPresses {
                    turning_on: "show notifications beside the window that sent them",
                    turning_off: "show notifications in the screen corner",
                },
                |input| SwitchReading::from(SwitchPosition::from(input.toast_arrangement)),
            )),
        )];
        indicators.extend(group_indicators);
        Self { indicators, state }
    }
}

impl From<KeyedChildEvent<NotificationPopupIndicatorKey, SettingMessage>>
    for NotificationPopupsMessage
{
    fn from(event: KeyedChildEvent<NotificationPopupIndicatorKey, SettingMessage>) -> Self {
        NotificationPopupsMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for NotificationPopupsMessage {
    fn from(message: NodeStateMessage) -> Self {
        NotificationPopupsMessage::State(message)
    }
}

impl Index<NotificationPopupIndicatorKey> for NotificationPopupsGroup {
    type Output = dyn IndicatorNode<NotificationPopupsGroup>;

    fn index(&self, key: NotificationPopupIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for NotificationPopupsGroup {
    type ChildKey = NotificationPopupIndicatorKey;
    type Child = dyn IndicatorNode<NotificationPopupsGroup>;
    type ChildMessage = SettingMessage;
    type ChildInput<'parent> = NotificationPopupsInput<'parent>;
    type Message = NotificationPopupsMessage;

    fn child_keys(&self) -> impl Iterator<Item = NotificationPopupIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for NotificationPopupsGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::NotificationPopups.title())
    }
}

impl GroupNode for NotificationPopupsGroup {
    type Parent = SettingsMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(
        &'node self,
        input: SettingsInput<'node>,
    ) -> NotificationPopupsInput<'node> {
        NotificationPopupsInput {
            layer: &input.parent_state.shell_settings.notification_popups,
            toast_arrangement: input.parent_state.toast_arrangement,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Stack(Weight::Regular).into()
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
            icon: self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn subscription(
        &self,
        _input: SettingsInput<'_>,
        _config: &Config,
    ) -> Subscription<NotificationPopupsMessage> {
        Subscription::none()
    }

    fn update(
        &mut self,
        group_key: &SettingsGroupKey,
        message: NotificationPopupsMessage,
        _input: SettingsInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NotificationPopupsMessage> {
        match message {
            NotificationPopupsMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => {
                indicator_state_changed(&mut self.indicators, key, message, group_key, &self.state)
            }
            NotificationPopupsMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
            NotificationPopupsMessage::Indicator(KeyedChildEvent {
                key: NotificationPopupIndicatorKey::ToastLayout,
                event: ChildEvent::Node(SettingMessage::Pressed),
            }) => NodeAction::Shell(ShellRequest::Notification(NotificationMessage::Preference(
                ToastPreferenceMessage::ToggleToastArrangement,
            ))),
            _ => NodeAction::None,
        }
    }

    fn parent_reading_liveness(&self) -> Liveness {
        self.state.liveness()
    }
}

impl From<KeyedGroupMessage<SettingsGroupKey, NotificationPopupsMessage>> for SettingsMenuMessage {
    fn from(keyed: KeyedGroupMessage<SettingsGroupKey, NotificationPopupsMessage>) -> Self {
        SettingsMenuMessage::NotificationPopups(keyed.message)
    }
}

impl TryFrom<SettingsMenuMessage> for NotificationPopupsMessage {
    type Error = SettingsMenuMessage;

    fn try_from(message: SettingsMenuMessage) -> Result<Self, SettingsMenuMessage> {
        match message {
            SettingsMenuMessage::NotificationPopups(message) => Ok(message),
            other => Err(other),
        }
    }
}
