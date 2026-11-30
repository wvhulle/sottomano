use iced::Task;
use sottomano_desktop_sources::{
    desktop_windows_apps::desktop_entry_changes,
    system_protocol_clients::dbus_desktop_buses::DesktopBusEvent,
};
use sottomano_widgets::{
    hover_cards::hover_card_transition::CardRetention,
    notification_toasts::toast_updates::StoppedChangeWatch,
};

use crate::{
    desktop_shell::{ConfiguredWorkspaceOrder, DesktopBusLink, DesktopShell},
    monitors::monitor_surfaces::SurfaceRole,
    pointer_drag::ShellDrag,
    shell_message::Message,
};

impl DesktopShell {
    #[allow(clippy::too_many_lines)]
    pub(crate) fn dispatch_message(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Output(change) => self.apply_output_change(change),
            Message::OutputWindows(msg) => self.update_output_windows(msg),
            Message::AppLauncher(launcher_message) => self.update_app_launcher(launcher_message),
            Message::TrackerLoaded(launches) => self.load_launch_tracker(launches),
            Message::DesktopEntriesLoaded(entries) => self.load_desktop_entries(entries),
            Message::ReloadDesktopEntries => {
                Task::perform(desktop_entry_changes::load(), Message::DesktopEntriesLoaded)
            }
            Message::IconThemeChanged(theme_name) => self
                .icon_catalog
                .reindex(theme_name)
                .map(Message::IconCatalog),
            Message::IconCatalog(catalog_message) => self
                .icon_catalog
                .update(catalog_message, &self.desktop_entries)
                .map(Message::IconCatalog),
            Message::FaviconsResolved(raw) => {
                self.favicons.merge(raw).map(Message::FaviconsResolved)
            }
            Message::FirefoxProfileChanged(Ok(())) => self
                .favicons
                .retry_unresolved()
                .map(Message::FaviconsResolved),
            Message::FirefoxProfileChanged(Err(watch_failure)) => {
                self.show_change_watch_failure(StoppedChangeWatch::FirefoxProfile, &watch_failure)
            }
            Message::Notification(msg) => self.update_notification(msg),
            Message::ShellNotices(notices) => self.show_shell_notices(notices),
            Message::NotificationServerFailed(server_failure) => {
                tracing::error!("notifications: server stopped, restarting: {server_failure}");
                Task::none()
            }
            Message::Tray(msg) => self.update_tray(msg),
            Message::WindowMenuBar(msg) => self.update_window_menu_bar(msg),
            Message::PanelMenus(message) => self.update_panel_menus(message),
            Message::GroupMenuState(msg) => self.update_group_menus(msg),
            Message::Interaction(interaction) => self.interact(interaction),
            Message::ConfigFileChanged(Ok(())) => self.reload_config(),
            Message::ConfigFileChanged(Err(watch_failure)) => {
                self.show_change_watch_failure(StoppedChangeWatch::ConfigFile, &watch_failure)
            }
            Message::ConfigLoaded(Ok(config)) => self.adopt_config(*config),
            Message::ConfigLoaded(Err(error)) => self.reject_config(&error),
            Message::Compositor(update) => self.apply_compositor_update(update),
            Message::WindowClosed(window) => self.forget_window(window),
            Message::PointerLeft => {
                self.pointer_drag = ShellDrag::Idle;
                self.leave_popups()
            }
            Message::SurfacePressed(surface) => {
                let on_toast = self
                    .surfaces
                    .get(&surface)
                    .is_some_and(|host| matches!(host.role, SurfaceRole::NotificationToasts));
                if on_toast
                    && self.hover_card.menu.transition.shown_retention()
                        == CardRetention::UntilDismissed
                {
                    self.dismiss_menu()
                } else {
                    Task::none()
                }
            }
            Message::PointerDrag(msg) => self.update_pointer_drag(msg),
            Message::CompositorRequestFailed(failure) => self.show_compositor_failure(&failure),
            Message::DesktopBus(Ok(DesktopBusEvent::Connected(buses))) => {
                self.desktop_buses = DesktopBusLink::Connected(buses);
                Task::none()
            }
            Message::DesktopBus(Ok(DesktopBusEvent::Disconnected)) => {
                tracing::warn!("desktop buses: connection closed, reconnecting");
                self.desktop_buses = DesktopBusLink::Disconnected;
                Task::none()
            }
            Message::DesktopBus(Err(failure)) => {
                tracing::error!("desktop buses: {failure}");
                self.notifications
                    .show_bus_failure(
                        &failure,
                        &self.indicator_groups.toast_context(
                            &self.compositor,
                            &self.config,
                            self.clock,
                        ),
                    )
                    .map(Message::from)
            }
            Message::ConfiguredWorkspacesRead(Ok(configured)) => {
                self.configured_workspaces = ConfiguredWorkspaceOrder::Read(configured);
                Task::none()
            }
            Message::ConfiguredWorkspacesRead(Err(reason)) => {
                tracing::warn!("compositor config: {reason}");
                Task::none()
            }
            Message::HoverCardHideElapsed(kind) => self.leave_popup_after_grace(kind),
            Message::TypingUnderCards(signal) => {
                self.typing_under_cards.update(
                    signal,
                    self.clock.instant,
                    &self.config.overlay_surfaces,
                );
                Task::none()
            }
            Message::OutputsResolved(outputs) => self.adopt_outputs(outputs),
            Message::Redraw => {
                self.notifications.prune(self.clock.instant);
                self.indicator_groups
                    .output_windows
                    .settle_workspace_slides(self.clock.instant);
                Task::none()
            }
            Message::HoverCardFadeElapsed
            | Message::LayoutChange { .. }
            | Message::BlurOptionChange { .. }
            | Message::PopUpReposition { .. }
            | Message::SetInputRegion { .. }
            | Message::RequestActivationToken { .. }
            | Message::LayerChange { .. }
            | Message::MarginChange { .. }
            | Message::ExclusiveZoneChange { .. }
            | Message::KeyboardInteractivityChange { .. }
            | Message::VirtualKeyboardPressed { .. }
            | Message::NewLayerShell { .. }
            | Message::NewBaseWindow { .. }
            | Message::NewPopUp { .. }
            | Message::NewMenu { .. }
            | Message::NewInputPanel { .. }
            | Message::RemoveWindow(_)
            | Message::RedrawWindow(_)
            | Message::SetForeignParent { .. }
            | Message::ExportToplevel { .. }
            | Message::UnexportToplevel(_)
            | Message::ForgetLastOutput => Task::none(),
        }
    }
}
