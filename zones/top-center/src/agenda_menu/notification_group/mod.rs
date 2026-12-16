pub mod alert_sound;
mod do_not_disturb;
pub mod pending_notifications;

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{Alignment, Element, widget::row};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, PanelItem,
    PanelNode, PinState,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_toml_config::Config;

pub use self::do_not_disturb::DoNotDisturbMessage;
use self::{
    alert_sound::{ALERT_SOUND_NAME, AlertSound, AlertSoundMessage, AlertSoundSwitch},
    do_not_disturb::{DO_NOT_DISTURB_NAME, DoNotDisturb},
    pending_notifications::{NotificationStatus, PENDING_NOTIFICATIONS_NAME, PendingNotifications},
};
use crate::agenda_menu::quiet_schedule_group::QuietScheduleGroup;

#[derive(Clone, Copy)]
pub struct NotificationFromParent<'parent> {
    pub status: NotificationStatus,
    pub alert_sound: AlertSound,
    pub quiet_schedule: &'parent QuietScheduleGroup,
}

pub struct NotificationGroup {
    pub pending_notifications: PendingNotifications,
    pub do_not_disturb: DoNotDisturb,
    pub alert_sound: AlertSoundSwitch,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum NotificationGroupMessage {
    PendingNotifications(NodeStateMessage),
    DoNotDisturb(DoNotDisturbMessage),
    AlertSound(AlertSoundMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for NotificationGroupMessage {
    fn from(message: NodeStateMessage) -> Self {
        NotificationGroupMessage::State(message)
    }
}

impl Default for NotificationGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::Notification,
        ));
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        Self {
            pending_notifications: PendingNotifications {
                state: row_state(PENDING_NOTIFICATIONS_NAME),
            },
            do_not_disturb: DoNotDisturb {
                state: row_state(DO_NOT_DISTURB_NAME),
            },
            alert_sound: AlertSoundSwitch {
                state: row_state(ALERT_SOUND_NAME),
            },
            state,
        }
    }
}

impl NotificationGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Notification.title())
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: NotificationFromParent<'node>,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, NotificationGroupMessage>> {
        vec![
            self.pending_notifications.state.menu_item(
                self.pending_notifications
                    .view(
                        config,
                        clock,
                        DrawPlacement::MenuRow(layout),
                        input,
                        &self.state,
                    )
                    .map(NotificationGroupMessage::PendingNotifications),
                &self.state,
            ),
            self.do_not_disturb.state.menu_item(
                self.do_not_disturb
                    .view(
                        config,
                        clock,
                        DrawPlacement::MenuRow(layout),
                        input,
                        &self.state,
                    )
                    .map(NotificationGroupMessage::DoNotDisturb),
                &self.state,
            ),
            self.alert_sound.state.menu_item(
                self.alert_sound
                    .view(
                        config,
                        clock,
                        DrawPlacement::MenuRow(layout),
                        input,
                        &self.state,
                    )
                    .map(NotificationGroupMessage::AlertSound),
                &self.state,
            ),
        ]
    }

    #[must_use]
    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        clock: Clock,
        status: NotificationStatus,
        alert_sound: AlertSound,
        quiet_schedule: &QuietScheduleGroup,
    ) -> Option<HoverCard> {
        let headline_name = self.pending_notifications.name();
        let row = self.state.headline_row(row, &headline_name);
        let input = NotificationFromParent {
            status,
            alert_sound,
            quiet_schedule,
        };
        match row {
            name if *name == self.pending_notifications.name() => Some(
                self.pending_notifications
                    .hover_card(config, clock, input, &self.state),
            ),
            name if *name == self.do_not_disturb.name() => {
                Some(
                    self.do_not_disturb
                        .hover_card(config, clock, input, &self.state),
                )
            }
            name if *name == self.alert_sound.name() => {
                Some(
                    self.alert_sound
                        .hover_card(config, clock, input, &self.state),
                )
            }
            _ => None,
        }
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<NotificationGroupMessage> {
        NodeAction::Batch(vec![
            self.pending_notifications
                .update(message.clone(), config, clock, &self.state)
                .map(NotificationGroupMessage::PendingNotifications),
            self.do_not_disturb
                .update(
                    DoNotDisturbMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(NotificationGroupMessage::DoNotDisturb),
            self.alert_sound
                .update(
                    AlertSoundMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(NotificationGroupMessage::AlertSound),
        ])
    }
}

impl PanelNode for NotificationGroup {
    type Message = NotificationGroupMessage;
    type FromParent<'parent> = NotificationFromParent<'parent>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NotificationGroupMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, NotificationGroupMessage> {
            IconGlyph::from(Phosphor::Tray(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(PendingNotifications::value_view(config, from_parent.status))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::Handle(_) => row![
                PendingNotifications::icon_view(config, from_parent.status),
                PendingNotifications::value_view(config, from_parent.status)
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::PanelItem => row((self.state.pin == PinState::Pinned)
                .then(|| {
                    PanelItem::new(PendingNotifications::icon_view(config, from_parent.status))
                        .value(PendingNotifications::value_view(config, from_parent.status))
                        .group_view(&self.state, config)
                })
                .into_iter()
                .chain(
                    [
                        (self.pending_notifications.state.effective_pin(&self.state)
                            == PinState::Pinned)
                            .then(|| {
                                self.pending_notifications
                                    .view(
                                        config,
                                        clock,
                                        DrawPlacement::PanelItem,
                                        from_parent,
                                        &self.state,
                                    )
                                    .map(NotificationGroupMessage::PendingNotifications)
                            }),
                        (self.do_not_disturb.state.effective_pin(&self.state) == PinState::Pinned)
                            .then(|| {
                                self.do_not_disturb
                                    .view(
                                        config,
                                        clock,
                                        DrawPlacement::PanelItem,
                                        from_parent,
                                        &self.state,
                                    )
                                    .map(NotificationGroupMessage::DoNotDisturb)
                            }),
                        (self.alert_sound.state.effective_pin(&self.state) == PinState::Pinned)
                            .then(|| {
                                self.alert_sound
                                    .view(
                                        config,
                                        clock,
                                        DrawPlacement::PanelItem,
                                        from_parent,
                                        &self.state,
                                    )
                                    .map(NotificationGroupMessage::AlertSound)
                            }),
                    ]
                    .into_iter()
                    .flatten(),
                ))
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn update(
        &mut self,
        message: NotificationGroupMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NotificationGroupMessage> {
        match message {
            NotificationGroupMessage::PendingNotifications(message) => self
                .pending_notifications
                .update(message, config, clock, &self.state)
                .map(NotificationGroupMessage::PendingNotifications),
            NotificationGroupMessage::DoNotDisturb(message) => self
                .do_not_disturb
                .update(message, config, clock, &self.state)
                .map(NotificationGroupMessage::DoNotDisturb),
            NotificationGroupMessage::AlertSound(message) => self
                .alert_sound
                .update(message, config, clock, &self.state)
                .map(NotificationGroupMessage::AlertSound),
            NotificationGroupMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            NotificationGroupMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }
}
