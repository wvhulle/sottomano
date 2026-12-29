use iced::Task;
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_panel_menus::{
    panel_bars::top_bar::TopBarMessage, panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_surfaces::notification_toasts::toast_messages::{
    NotificationMessage, ToastLifecycleMessage,
};
use sottomano_system_readings::desktop_notifications::quiet_requests::{
    QuietRequest, QuietStatus, QuietStatusPublisher,
};
use sottomano_top_center_zone::{
    TopCenterMessage,
    agenda_menu::{menu_routing::AgendaMenuMessage, quiet_schedule_group::QuietScheduleMessage},
};

use crate::{desktop_shell::DesktopShell, shell_message::Message};

pub(crate) enum QuietStatusLink {
    Unpublished,
    Publishing(QuietStatusPublisher),
}

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    pub(crate) fn adopt_quiet_status_publisher(
        &mut self,
        publisher: QuietStatusPublisher,
    ) -> Task<Message> {
        self.quiet_status_link = QuietStatusLink::Publishing(publisher);
        let current_status = self
            .panel_contents
            .panel_menus
            .shared_state
            .quiet_schedule
            .published_status;
        self.publish_quiet_status(current_status)
    }

    pub(crate) fn publish_quiet_status(&self, status: QuietStatus) -> Task<Message> {
        let QuietStatusLink::Publishing(publisher) = &self.quiet_status_link else {
            return Task::none();
        };
        let publisher = publisher.clone();
        Task::future(async move {
            if let Err(publish_failure) = publisher.publish(status).await {
                tracing::warn!(error = %publish_failure, "quiet control: publish status");
            }
        })
        .discard()
    }

    pub(crate) fn follow_quiet_request(&mut self, request: QuietRequest) -> Task<Message> {
        self.update_panel_menus(PanelMenusMessage::Top(TopBarMessage::Center(
            TopCenterMessage::Agenda(AgendaMenuMessage::QuietSchedule(
                QuietScheduleMessage::Requested(request),
            )),
        )))
    }

    pub(crate) fn forget_bus_peer(&mut self, peer_name: String) -> Task<Message> {
        let reporting_browsers = self.firefox_tabs.by_browser.len();
        self.firefox_tabs.forget_departed_reporter(&peer_name);
        if self.firefox_tabs.by_browser.len() != reporting_browsers {
            self.derive_window_snapshot();
        }
        let toasts_closed = self.update_notification(NotificationMessage::Lifecycle(
            ToastLifecycleMessage::SenderLeft(peer_name.clone()),
        ));
        let hold_released = self.follow_quiet_request(QuietRequest::HolderLeft(peer_name));
        Task::batch([toasts_closed, hold_released])
    }
}
