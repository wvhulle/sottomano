use std::process;

use iced::Task;
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_panel_menus::panel_menus::menu_routing::PanelMenusMessage;
use sottomano_panel_nodes::group_indicators::node_tree::NodeStateMessage;
use sottomano_surfaces::{
    hover_cards::hover_card_transition::CardRetention,
    icon_catalog::drawable_icon_catalog::{CatalogUpdate, ThemeReport},
    notification_toasts::{ongoing_toast::OngoingKey, toast_updates::StoppedChangeWatch},
};
use sottomano_system_readings::{
    desktop_windows_apps::desktop_entry_changes,
    system_protocol_clients::dbus_desktop_buses::{ClosedBus, DesktopBusEvent, DesktopBusLink},
};

use crate::{
    BUS_LOST_EXIT_CODE, desktop_panels::panel_slot_drag::ShellDrag, desktop_shell::DesktopShell,
    screen_outputs::monitor_surfaces::SurfaceRole, shell_message::Message,
};

impl<Backend: CompositorBackend> DesktopShell<Backend> {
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
            Message::IconThemeChanged(Ok(theme_name)) => self
                .icon_catalog
                .reindex(theme_name)
                .map(Message::IconCatalog),
            Message::IconThemeChanged(Err(setting_failure)) => {
                let theme_report = self.icon_catalog.fail_setting(setting_failure);
                self.report_icon_theme(theme_report)
            }
            Message::IconCatalog(catalog_message) => {
                let CatalogUpdate { task, theme_report } = self
                    .icon_catalog
                    .update(catalog_message, &self.desktop_entries);
                Task::batch([
                    task.map(Message::IconCatalog),
                    self.report_icon_theme(theme_report),
                ])
            }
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
            Message::WindowMenuBar(msg) => self.update_window_menu_bar(msg),
            Message::PanelMenus(message) => self.update_panel_menus(message),
            Message::NodeStates(msg) => self.update_group_menus(msg),
            Message::Interaction(interaction) => self.interact(interaction),
            Message::ConfigFileChanged(Ok(())) => self.reload_config(),
            Message::ConfigFileChanged(Err(watch_failure)) => {
                self.show_change_watch_failure(StoppedChangeWatch::ConfigFile, &watch_failure)
            }
            Message::ConfigLoaded(Ok(config)) => self.adopt_config(*config),
            Message::ConfigLoaded(Err(error)) => self.reject_config(&error),
            Message::Compositor(update) => self.apply_compositor_update(update),
            Message::WindowPairingRefreshed(refresh) => self.finish_window_pairing(refresh),
            Message::ShellIntegration(shell_event) => self.integrate_shell_event(shell_event),
            Message::QuietRequested(quiet_request) => self.follow_quiet_request(quiet_request),
            Message::QuietStatusPublisherReady(publisher) => {
                self.adopt_quiet_status_publisher(publisher)
            }
            Message::AppearanceRequested(appearance_request) => {
                self.follow_appearance_request(appearance_request)
            }
            Message::AppearanceStatusPublisherReady(publisher) => {
                self.adopt_appearance_status_publisher(publisher)
            }
            Message::BusPeerLeft(peer_name) => self.forget_bus_peer(peer_name),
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
            Message::MenuHintModifiers(hint_modifiers) => {
                self.follow_hint_modifiers(hint_modifiers);
                Task::none()
            }
            Message::HintLetterPressed(letter_press) => self.toggle_hinted_topic(letter_press),
            Message::CompositorRequestFailed(failure) => self.show_compositor_failure(&failure),
            Message::DesktopBus(Ok(DesktopBusEvent::Connected(buses))) => {
                self.desktop_buses = DesktopBusLink::Connected(buses);
                self.update_panel_menus(PanelMenusMessage::Shared(NodeStateMessage::Buses(
                    self.desktop_buses.clone(),
                )))
            }
            Message::DesktopBus(Ok(DesktopBusEvent::Closed(closed))) => {
                stop_on_bus_loss(&BusLoss::Closed(closed))
            }
            Message::DesktopBus(Err(failure)) => stop_on_bus_loss(&BusLoss::ConnectFailed(failure)),
            Message::WorkspaceSwitcher(switcher_message) => {
                self.update_workspace_switcher(switcher_message)
            }
            Message::WindowPreference(preference) => self.update_window_preference(preference),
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
                self.panel_contents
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
            | Message::AcceptFileDrops { .. }
            | Message::StartFileDrag { .. }
            | Message::ExportToplevel { .. }
            | Message::UnexportToplevel(_)
            | Message::ForgetLastOutput => Task::none(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
enum BusLoss {
    #[error("could not connect to the desktop D-Bus: {0}")]
    ConnectFailed(zbus::Error),
    #[error(transparent)]
    Closed(ClosedBus),
}

fn stop_on_bus_loss(loss: &BusLoss) -> ! {
    tracing::error!(cause = %loss, "desktop D-Bus lost, the shell stops");
    process::exit(i32::from(BUS_LOST_EXIT_CODE))
}

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    fn report_icon_theme(&mut self, theme_report: ThemeReport) -> Task<Message> {
        match theme_report {
            ThemeReport::Unchanged => Task::none(),
            ThemeReport::Healthy => self
                .notifications
                .withdraw_ongoing(&OngoingKey::IconTheme, &self.config, self.clock.instant)
                .map(Message::from),
            ThemeReport::Problem(problem) => {
                tracing::error!(cause = %problem, "icon theme problem");
                let problem_toast = self
                    .notifications
                    .icon_theme_problem_toast(&problem, self.clock.wall);
                self.admit_toast(problem_toast)
            }
        }
    }
}
