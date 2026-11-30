use std::collections::HashMap;

use iced::{Task, window::Id};
use sottomano_widgets::{
    group_indicators::{
        indicator_group_content::GroupToastRequests,
        indicator_group_interaction::IndicatorGroupInteraction,
    },
    group_menus::group_menu_state::{GroupMenuMessage, PanelRaise},
    hover_cards::PopupMessage,
    notification_toasts::{
        ToastContext, shell_notice::ShellNotice, toast_messages::NotificationMessage,
    },
    panel_menus::{
        agenda_menu::{
            notification_group,
            notification_group::NotificationGroupMessage,
            quiet_schedule_group::{
                QuietChange, QuietScheduleMessage, QuietUpdate, quiet_window::QuietPhase,
            },
        },
        session_menu::idle_pause_groups::ScreenOffOverride,
    },
};

use crate::{
    desktop_shell::DesktopShell,
    panels::composed_menu_topics,
    shell_message::{Message, ShellInteraction},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AlertRescanNeed {
    Rescans,
    Skips,
}

pub(crate) fn alert_rescan_need(message: &Message) -> AlertRescanNeed {
    match message {
        Message::GroupMenuState(menu_message)
        | Message::Interaction(ShellInteraction::Group(IndicatorGroupInteraction::GroupMenus(
            menu_message,
        ))) => menu_rescan_need(menu_message),
        Message::Interaction(ShellInteraction::Popup(PopupMessage::HoverCard(_)))
        | Message::Redraw
        | Message::HoverCardFadeElapsed
        | Message::HoverCardHideElapsed(_)
        | Message::PointerLeft
        | Message::SurfacePressed(_)
        | Message::TypingUnderCards(_) => AlertRescanNeed::Skips,
        _ => AlertRescanNeed::Rescans,
    }
}

fn menu_rescan_need(menu_message: &GroupMenuMessage) -> AlertRescanNeed {
    match menu_message {
        GroupMenuMessage::InspectRow { .. } | GroupMenuMessage::Menu { .. } => {
            AlertRescanNeed::Skips
        }
        _ => AlertRescanNeed::Rescans,
    }
}

pub(crate) struct GroupAlertScan {
    pub toast_requests: GroupToastRequests,
    pub panel_raises: Vec<PanelRaise>,
}

impl DesktopShell {
    pub(crate) fn scan_group_alerts(&self) -> GroupAlertScan {
        let locale = self.config.calendar.locale;
        let group_menus: Vec<_> = composed_menu_topics()
            .map(|topic| self.topic_group_menu(topic))
            .collect();
        let toast_requests = group_menus
            .iter()
            .map(|group_menu| group_menu.toast_requests(locale, self.clock))
            .collect();
        let promotion_severity = self.config.group_menus.alert_promotion_severity;
        let panel_raises = group_menus
            .iter()
            .flat_map(|group_menu| group_menu.panel_raises(promotion_severity))
            .collect();
        GroupAlertScan {
            toast_requests,
            panel_raises,
        }
    }

    pub(crate) fn show_shell_notices(&mut self, notices: Vec<ShellNotice>) -> Task<Message> {
        let watched_families = match self.open_group_menu() {
            Some(topic) => self.topic_group_menu(topic).open_group_menu().families,
            None => Vec::new(),
        };
        let unwatched_notices = notices
            .into_iter()
            .filter(|notice| !watched_families.contains(&notice.family))
            .collect();
        let context =
            self.indicator_groups
                .toast_context(&self.compositor, &self.config, self.clock);
        self.notifications
            .show_shell_notices(unwatched_notices, &context)
            .map(Message::from)
    }

    pub fn update_notification(&mut self, msg: NotificationMessage) -> Task<Message> {
        let toast_surfaces: HashMap<String, Id> = self
            .notification_toast_surfaces()
            .map(|(id, output)| (output.to_owned(), id))
            .collect();
        self.notifications
            .update(
                msg,
                &ToastContext::new(
                    &self.compositor,
                    &self.config,
                    self.indicator_groups.notification_settings(),
                    self.indicator_groups
                        .panel_menus
                        .agenda
                        .quiet_schedule_group
                        .phase,
                    self.clock,
                ),
                &|output| toast_surfaces.get(output).copied(),
            )
            .map(Message::from)
    }

    pub fn update_notification_group(&mut self, msg: NotificationGroupMessage) -> Task<Message> {
        match self
            .indicator_groups
            .panel_menus
            .agenda
            .notification_group
            .update(msg)
        {
            notification_group::Action::Run(task) => task.map(Message::NotificationGroup),
            notification_group::Action::ToggleDoNotDisturb => {
                self.update_quiet_schedule(QuietScheduleMessage::ToggleQuietNow)
            }
        }
    }

    pub fn update_quiet_schedule(&mut self, msg: QuietScheduleMessage) -> Task<Message> {
        let QuietUpdate { task, change } = self
            .indicator_groups
            .panel_menus
            .agenda
            .quiet_schedule_group
            .update(msg, self.clock);
        Task::batch([
            task.map(Message::QuietSchedule),
            self.apply_quiet_change(change),
        ])
    }

    fn apply_quiet_change(&mut self, change: QuietChange) -> Task<Message> {
        match change {
            QuietChange::Unchanged => Task::none(),
            QuietChange::ScreenOffAfter(timeout) => self
                .indicator_groups
                .panel_menus
                .session
                .idle_pause_groups
                .override_screen_off(ScreenOffOverride::QuietHours(timeout))
                .map(Message::IdleTimeouts),
            QuietChange::ScreenOffFollowsIdleTimer => self
                .indicator_groups
                .panel_menus
                .session
                .idle_pause_groups
                .override_screen_off(ScreenOffOverride::FollowsSlider)
                .map(Message::IdleTimeouts),
            QuietChange::Ended => {
                let released = self
                    .notifications
                    .release_held(&ToastContext::new(
                        &self.compositor,
                        &self.config,
                        self.indicator_groups.notification_settings(),
                        QuietPhase::Inactive,
                        self.clock,
                    ))
                    .map(Message::from);
                Task::batch([
                    released,
                    self.indicator_groups
                        .panel_menus
                        .session
                        .idle_pause_groups
                        .override_screen_off(ScreenOffOverride::FollowsSlider)
                        .map(Message::IdleTimeouts),
                ])
            }
        }
    }
}
