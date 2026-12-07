pub mod alert_sound;
mod do_not_disturb;
pub mod pending_notifications;

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis},
    theming::text_color,
};
use iced::{Alignment, Element, widget::row};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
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
use crate::{
    group_indicators::node_tree::{
        CardedNode, GroupState, IndicatorState, NodeAction, NodePlace, NodeStateMessage, PanelItem,
        PanelNode, PinState,
    },
    top_center_zone::agenda_menu::quiet_schedule_group::QuietScheduleGroup,
};

#[derive(Clone, Copy)]
pub struct NotificationInput<'input> {
    pub status: NotificationStatus,
    pub alert_sound: AlertSound,
    pub quiet_schedule: &'input QuietScheduleGroup,
    pub place: NodePlace,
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
        let row_state = |name| IndicatorState::from(state.row_key(NodeName::fixed(name)));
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
        input: NotificationInput<'node>,
    ) -> Vec<MenuItem<'node, NotificationGroupMessage>> {
        vec![
            self.pending_notifications.state.menu_item(
                self.pending_notifications
                    .view(config, clock, input)
                    .map(NotificationGroupMessage::PendingNotifications),
            ),
            self.do_not_disturb.state.menu_item(
                self.do_not_disturb
                    .view(config, clock, input)
                    .map(NotificationGroupMessage::DoNotDisturb),
            ),
            self.alert_sound.state.menu_item(
                self.alert_sound
                    .view(config, clock, input)
                    .map(NotificationGroupMessage::AlertSound),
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
        let input = NotificationInput {
            status,
            alert_sound,
            quiet_schedule,
            place: NodePlace::PanelItem,
        };
        match row {
            name if *name == self.pending_notifications.name() => {
                Some(self.pending_notifications.hover_card(config, clock, input))
            }
            name if *name == self.do_not_disturb.name() => {
                Some(self.do_not_disturb.hover_card(config, clock, input))
            }
            name if *name == self.alert_sound.name() => Some(
                self.alert_sound
                    .gestures(config, input)
                    .hover_card(Vec::new()),
            ),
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
                .update(message.clone(), config, clock)
                .map(NotificationGroupMessage::PendingNotifications),
            self.do_not_disturb
                .update(DoNotDisturbMessage::State(message.clone()), config, clock)
                .map(NotificationGroupMessage::DoNotDisturb),
            self.alert_sound
                .update(AlertSoundMessage::State(message.clone()), config, clock)
                .map(NotificationGroupMessage::AlertSound),
        ])
    }
}

impl PanelNode for NotificationGroup {
    type Message = NotificationGroupMessage;
    type Input<'input> = NotificationInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: NotificationInput<'node>,
    ) -> Element<'node, NotificationGroupMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, NotificationGroupMessage> {
            IconGlyph::from(Phosphor::Tray(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match input.place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(PendingNotifications::value_view(config, input.status))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::Handle(_) => row![
                PendingNotifications::icon_view(config, input.status),
                PendingNotifications::value_view(config, input.status)
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
            NodePlace::PanelItem => row((self.state.pin == PinState::Pinned)
                .then(|| {
                    PanelItem::new(PendingNotifications::icon_view(config, input.status))
                        .value(PendingNotifications::value_view(config, input.status))
                        .group_view(&self.state, config)
                })
                .into_iter()
                .chain(
                    [
                        (self.pending_notifications.state.effective_pin() == PinState::Pinned)
                            .then(|| {
                                self.pending_notifications
                                    .view(
                                        config,
                                        clock,
                                        NotificationInput {
                                            place: NodePlace::PanelItem,
                                            ..input
                                        },
                                    )
                                    .map(NotificationGroupMessage::PendingNotifications)
                            }),
                        (self.do_not_disturb.state.effective_pin() == PinState::Pinned).then(
                            || {
                                self.do_not_disturb
                                    .view(
                                        config,
                                        clock,
                                        NotificationInput {
                                            place: NodePlace::PanelItem,
                                            ..input
                                        },
                                    )
                                    .map(NotificationGroupMessage::DoNotDisturb)
                            },
                        ),
                        (self.alert_sound.state.effective_pin() == PinState::Pinned).then(|| {
                            self.alert_sound
                                .view(
                                    config,
                                    clock,
                                    NotificationInput {
                                        place: NodePlace::PanelItem,
                                        ..input
                                    },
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
    ) -> NodeAction<NotificationGroupMessage> {
        match message {
            NotificationGroupMessage::PendingNotifications(message) => self
                .pending_notifications
                .update(message, config, clock)
                .map(NotificationGroupMessage::PendingNotifications),
            NotificationGroupMessage::DoNotDisturb(message) => self
                .do_not_disturb
                .update(message, config, clock)
                .map(NotificationGroupMessage::DoNotDisturb),
            NotificationGroupMessage::AlertSound(message) => self
                .alert_sound
                .update(message, config, clock)
                .map(NotificationGroupMessage::AlertSound),
            NotificationGroupMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            NotificationGroupMessage::State(message) => {
                let changed = self.state.update(message);
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.forward_to_rows(&inherit, config, clock)])
            }
        }
    }
}
