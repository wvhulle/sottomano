use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use chrono::{DateTime, Local};
use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState, IndicatorNode,
        KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage, panel_node::PanelNode,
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
    indicator_keys::notification_indicators::NotificationIndicatorKey,
    notification_toasts::toast_messages::{NotificationMessage, ToastPreferenceMessage},
};
use sottomano_toml_config::Config;

use self::{
    alert_sound::{AlertSound, AlertSoundSwitch},
    do_not_disturb::DoNotDisturb,
    pending_notifications::{NotificationStatus, PendingNotifications},
};
use crate::agenda_menu::quiet_schedule_group::QuietScheduleGroup;

pub mod alert_sound;
mod do_not_disturb;
pub mod pending_notifications;

#[derive(Clone, Copy)]
pub struct NotificationInput<'parent> {
    pub status: NotificationStatus,
    pub alert_sound: AlertSound,
    pub quiet_schedule: &'parent QuietScheduleGroup,
    pub now: DateTime<Local>,
}

pub struct NotificationGroup {
    pub indicators: ChildNodes<NotificationGroup>,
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
        &self.indicators[key]
    }
}

impl PanelNode for NotificationGroup {
    type ChildKey = NotificationIndicatorKey;
    type Child = dyn IndicatorNode<NotificationGroup>;
    type ChildMessage = NotificationIndicatorMessage;
    type ChildInput<'parent> = NotificationInput<'parent>;
    type Message = NotificationGroupMessage;

    fn child_keys(&self) -> impl Iterator<Item = NotificationIndicatorKey> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for NotificationGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Notification.title())
    }
}

impl Default for NotificationGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::Notification));
        Self {
            indicators: ChildNodes::default()
                .quiet(
                    &state,
                    NotificationIndicatorKey::PendingNotifications,
                    PendingNotifications::default(),
                )
                .quiet(
                    &state,
                    NotificationIndicatorKey::DoNotDisturb,
                    DoNotDisturb::default(),
                )
                .quiet(
                    &state,
                    NotificationIndicatorKey::NotificationSound,
                    AlertSoundSwitch::default(),
                ),
            state,
        }
    }
}

impl NotificationGroup {
    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        input: NotificationInput<'node>,
    ) -> Vec<MenuItem<'node, NotificationGroupMessage>> {
        self.indicators
            .menu_rows(input, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        input: NotificationInput<'node>,
    ) -> Element<'node, NotificationGroupMessage> {
        let icon = match placement {
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => self.indicators.icon(
                NotificationIndicatorKey::PendingNotifications,
                input,
                config,
                clock,
            ),
            DrawPlacement::GroupRow(_) | DrawPlacement::IndicatorRow(_) => {
                IconGlyph::from(Phosphor::Tray(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color)
            }
        };
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon,
                value: self.indicators.value(
                    NotificationIndicatorKey::PendingNotifications,
                    input,
                    config,
                    clock,
                ),
                gestures: NodeGestures::default(),
            },
            input,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        clock: Clock,
        input: NotificationInput<'_>,
    ) -> CardOffer {
        let headline = NodeName::Named(
            NotificationIndicatorKey::PendingNotifications
                .to_string()
                .into(),
        );
        self.indicators.named_card(
            self.state.headline_row(row, &headline),
            input,
            config,
            clock,
        )
    }

    pub fn update(
        &mut self,
        message: NotificationGroupMessage,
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
                ChildEvent::State(message) => {
                    self.indicators
                        .child_state_changed(key, message, &self.state)
                }
            },
            NotificationGroupMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }
}
