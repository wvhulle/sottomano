use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use chrono::{DateTime, Local};
use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        CardOffer, ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, IndicatorNode,
        KeyedChildEvent, KeyedGroupMessage, NodeAction, NodeGestures, NodeStateMessage,
        group_state_changed, indicator_state_changed, panel_node::PanelNode,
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
    indicator_keys::notification_indicators::NotificationIndicatorKey,
    menu_handles::menu_group_keys::AgendaGroupKey,
    notification_toasts::toast_messages::{NotificationMessage, ToastPreferenceMessage},
};
use sottomano_toml_config::Config;

use self::{
    alert_sound::AlertSoundSwitch,
    do_not_disturb::DoNotDisturb,
    pending_notifications::{NotificationStatus, PendingNotifications},
};
use crate::agenda_menu::{
    AgendaInput, AgendaMenu, menu_routing::AgendaMenuMessage,
    quiet_schedule_group::quiet_schedule_control::QuietScheduleControl,
};

pub mod alert_sound;
mod do_not_disturb;
pub mod pending_notifications;

#[derive(Clone, Copy)]
pub struct NotificationInput<'parent> {
    pub status: NotificationStatus,
    pub quiet_schedule: &'parent QuietScheduleControl,
    pub now: DateTime<Local>,
}

pub struct NotificationGroup {
    pub indicators: BTreeMap<NotificationIndicatorKey, Box<dyn IndicatorNode<NotificationGroup>>>,
    pub state: GroupState,
}

#[derive(Debug, Clone, Copy)]
pub enum NotificationIndicatorMessage {
    DoNotDisturbPressed,
    AlertSoundPressed,
}

#[derive(Debug, Clone)]
pub enum NotificationGroupMessage {
    Indicator(KeyedChildEvent<NotificationIndicatorKey, NotificationIndicatorMessage>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<NotificationIndicatorKey, NotificationIndicatorMessage>>
    for NotificationGroupMessage
{
    fn from(
        event: KeyedChildEvent<NotificationIndicatorKey, NotificationIndicatorMessage>,
    ) -> Self {
        NotificationGroupMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for NotificationGroupMessage {
    fn from(message: NodeStateMessage) -> Self {
        NotificationGroupMessage::State(message)
    }
}

impl Index<NotificationIndicatorKey> for NotificationGroup {
    type Output = dyn IndicatorNode<NotificationGroup>;

    fn index(&self, key: NotificationIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for NotificationGroup {
    type ChildKey = NotificationIndicatorKey;
    type Child = dyn IndicatorNode<NotificationGroup>;
    type ChildMessage = NotificationIndicatorMessage;
    type ChildInput<'parent> = NotificationInput<'parent>;
    type Message = NotificationGroupMessage;

    fn child_keys(&self) -> impl Iterator<Item = NotificationIndicatorKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for NotificationGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Notification.title())
    }
}

impl Default for NotificationGroup {
    fn default() -> Self {
        let state = GroupState::default();
        Self {
            indicators: {
                let indicators: [(
                    NotificationIndicatorKey,
                    Box<dyn IndicatorNode<NotificationGroup>>,
                ); 3] = [
                    (
                        NotificationIndicatorKey::PendingNotifications,
                        Box::new(PendingNotifications::default()),
                    ),
                    (
                        NotificationIndicatorKey::DoNotDisturb,
                        Box::new(DoNotDisturb::default()),
                    ),
                    (
                        NotificationIndicatorKey::NotificationSound,
                        Box::new(AlertSoundSwitch::default()),
                    ),
                ];
                BTreeMap::from(indicators)
            },
            state,
        }
    }
}

impl GroupNode for NotificationGroup {
    type Parent = AgendaMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: AgendaInput<'node>) -> NotificationInput<'node> {
        NotificationInput {
            status: input.notification_status,
            quiet_schedule: input.quiet_schedule,
            now: input.clock.local(),
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Tray(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        input: AgendaInput<'node>,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        let input = self.child_input(input);
        let icon = match placement {
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
                self[NotificationIndicatorKey::PendingNotifications].headline_icon(
                    NotificationIndicatorKey::PendingNotifications,
                    input,
                    config,
                    clock,
                )
            }
            DrawPlacement::GroupRow(_) | DrawPlacement::IndicatorRow(_) => self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
        };
        GroupHeadline {
            title: self.to_string(),
            icon,
            value: self[NotificationIndicatorKey::PendingNotifications].headline_value(
                NotificationIndicatorKey::PendingNotifications,
                input,
                config,
                clock,
            ),
            gestures: NodeGestures::default(),
        }
    }

    fn headline_card<'node>(
        &'node self,
        input: AgendaInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        self[NotificationIndicatorKey::PendingNotifications].hover_card(
            self.child_input(input),
            config,
            clock,
        )
    }

    fn update(
        &mut self,
        group_key: &AgendaGroupKey,
        message: NotificationGroupMessage,
        _input: AgendaInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NotificationGroupMessage> {
        match message {
            NotificationGroupMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(NotificationIndicatorMessage::DoNotDisturbPressed) => {
                    NodeAction::None
                }
                ChildEvent::Node(NotificationIndicatorMessage::AlertSoundPressed) => {
                    NodeAction::Shell(ShellRequest::Notification(NotificationMessage::Preference(
                        ToastPreferenceMessage::ToggleAlertSound,
                    )))
                }
                ChildEvent::State(message) => indicator_state_changed(
                    &mut self.indicators,
                    key,
                    message,
                    group_key,
                    &self.state,
                ),
            },
            NotificationGroupMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: AgendaInput<'_>,
        _config: &Config,
    ) -> Subscription<NotificationGroupMessage> {
        Subscription::none()
    }
}

impl From<KeyedGroupMessage<AgendaGroupKey, NotificationGroupMessage>> for AgendaMenuMessage {
    fn from(keyed: KeyedGroupMessage<AgendaGroupKey, NotificationGroupMessage>) -> Self {
        AgendaMenuMessage::Notification(keyed.message)
    }
}

impl TryFrom<AgendaMenuMessage> for NotificationGroupMessage {
    type Error = AgendaMenuMessage;

    fn try_from(message: AgendaMenuMessage) -> Result<Self, AgendaMenuMessage> {
        match message {
            AgendaMenuMessage::Notification(message) => Ok(message),
            other => Err(other),
        }
    }
}
