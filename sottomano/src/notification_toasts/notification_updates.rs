use std::collections::HashMap;

use corredo::popovers::{IconColumn, MenuRowLayout};
use iced::{Task, window::Id};
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_panel_menus::{
    indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_panel_nodes::{
    group_indicators::group_notices::{ActionableShellNotice, ShellNotice},
    group_menus::group_menu_state::GroupMenuMessage,
};
use sottomano_surfaces::{
    hover_cards::PopupMessage,
    indicator_group_key::IndicatorGroupFamily,
    notification_toasts::{toast_lifecycle::ToastContent, toast_messages::NotificationMessage},
};
use sottomano_system_readings::desktop_notifications::notification_data::{
    CompositorWindowText, SenderWindowHint,
};

use crate::{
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
        Message::NodeStates(menu_message)
        | Message::Interaction(ShellInteraction::Group(IndicatorGroupInteraction::GroupMenus(
            menu_message,
        ))) => menu_rescan_need(menu_message),
        Message::Interaction(
            ShellInteraction::Popup(PopupMessage::HoverCard(_))
            | ShellInteraction::PointerLeftSurface,
        )
        | Message::Redraw
        | Message::HoverCardHideElapsed(_)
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

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn show_shell_notices(&mut self, notices: Vec<ShellNotice>) -> Task<Message> {
        let watched_families = match self.open_group_menu() {
            Some(topic) => self
                .topic_cascade_groups(topic, MenuRowLayout::in_panel(IconColumn::Reserved), &[])
                .iter()
                .map(|group| IndicatorGroupFamily::from(&group.path))
                .collect(),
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
                &self.window_processes,
                &self.config,
                self.clock,
            )
            .map(Message::from)
    }

    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn show_actionable_notice(
        &mut self,
        actionable: ActionableShellNotice<PanelMenusMessage>,
    ) -> Task<Message> {
        self.notifications
            .show_actionable_notice(
                actionable.map_action_message(IndicatorGroupInteraction::PanelMenus),
                &self.window_placement,
                &self.window_processes,
                &self.config,
                self.clock,
            )
            .map(Message::from)
    }

    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn admit_toast(&mut self, toast: ToastContent<ShellInteraction>) -> Task<Message> {
        self.notifications
            .admit(
                toast,
                &self.window_placement,
                &self.window_processes,
                &self.config,
                self.clock,
            )
            .map(Message::from)
    }

    #[tracing::instrument(level = "trace", skip_all)]
    pub fn update_notification(
        &mut self,
        notification_message: NotificationMessage,
    ) -> Task<Message> {
        let toast_surfaces: HashMap<String, Id> = self
            .notification_toast_surfaces()
            .map(|toast_surface| (toast_surface.output.to_owned(), toast_surface.surface))
            .collect();
        let notification_message = match notification_message {
            NotificationMessage::Served { id, mut data } => {
                if let CompositorWindowText::Sent(window_text) = &data.compositor_window_text
                    && let Some(window) =
                        self.compositor_backend.notification_window_id(window_text)
                {
                    data.window_id_hint = SenderWindowHint::Window(window);
                }
                NotificationMessage::Served { id, data }
            }
            other_message => other_message,
        };
        self.notifications
            .update(
                notification_message,
                &self.window_placement,
                &self.window_processes,
                &self.config,
                self.clock,
                &|output| toast_surfaces.get(output).copied(),
            )
            .map(Message::from)
    }
}
