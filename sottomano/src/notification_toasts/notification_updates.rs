use std::collections::HashMap;

use iced::{Task, window::Id};
use sottomano_menus::{
    group_indicators::{
        group_notices::ShellNotice, indicator_group_content::GroupToastRequests,
        indicator_group_interaction::IndicatorGroupInteraction,
    },
    group_menus::group_menu_state::{GroupMenuMessage, PanelRaise},
};
use sottomano_surfaces::{
    hover_cards::PopupMessage,
    notification_toasts::{toast_lifecycle::ToastContent, toast_messages::NotificationMessage},
};

use crate::{
    desktop_panels::composed_menu_topics,
    desktop_shell::DesktopShell,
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
        self.notifications
            .show_shell_notices(
                unwatched_notices,
                &self.window_placement,
                self.panel_contents.output_windows.window_processes(),
                &self.config,
                self.clock,
            )
            .map(Message::from)
    }

    pub(crate) fn admit_toast(&mut self, toast: ToastContent<ShellInteraction>) -> Task<Message> {
        self.notifications
            .admit(
                toast,
                &self.window_placement,
                self.panel_contents.output_windows.window_processes(),
                &self.config,
                self.clock,
            )
            .map(Message::from)
    }

    pub fn update_notification(
        &mut self,
        notification_message: NotificationMessage,
    ) -> Task<Message> {
        let toast_surfaces: HashMap<String, Id> = self
            .notification_toast_surfaces()
            .map(|(id, output)| (output.to_owned(), id))
            .collect();
        self.notifications
            .update(
                notification_message,
                &self.window_placement,
                self.panel_contents.output_windows.window_processes(),
                &self.config,
                self.clock,
                &|output| toast_surfaces.get(output).copied(),
            )
            .map(Message::from)
    }
}
