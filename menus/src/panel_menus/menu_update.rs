use sottomano_compositor_model::compositor_requests::CompositorRequest;
use sottomano_surfaces::{
    hover_cards::{HoverCardMessage, IndicatorKey},
    notification_toasts::toast_messages::NotificationMessage,
    window_list::window_preferences::WindowPreferenceMessage,
    workspace_switcher::switcher_state::WorkspaceSwitcherMessage,
};
use sottomano_system_commands::desktop_windows_apps::status_notifier_tray_activation::TrayCommand;

use crate::{
    bottom_end_zone::session_menu::idle_pause_groups::ScreenOffOverride,
    bottom_start_zone::settings_menu::appearance_presets::AppearancePreset,
    group_indicators::app_window_focus::AppWindowFocus,
    panel_menus::app_launcher_menu::AppLauncherMessage,
};

pub enum ShellRequest<Message> {
    FocusAppWindow(AppWindowFocus<Message>),
    Compositor(CompositorRequest),
    RequestIcons,
    ReservePanelSpace,
    DismissMenu,
    Notification(NotificationMessage),
    WorkspaceSwitcher(WorkspaceSwitcherMessage),
    WindowPreference(WindowPreferenceMessage),
    SendTrayCommand(TrayCommand),
    AppLauncher(AppLauncherMessage),
    ApplyAppearancePreset(AppearancePreset),
    ScreenOffOverride(ScreenOffOverride),
    HoverCard(HoverCardMessage),
    InspectRow(IndicatorKey),
}

impl<Message> ShellRequest<Message> {
    pub fn map<Lifted>(self, lift: impl Fn(Message) -> Lifted) -> ShellRequest<Lifted> {
        match self {
            ShellRequest::FocusAppWindow(focus) => ShellRequest::FocusAppWindow(AppWindowFocus {
                owner: focus.owner,
                unmatched: lift(focus.unmatched),
            }),
            ShellRequest::Compositor(request) => ShellRequest::Compositor(request),
            ShellRequest::RequestIcons => ShellRequest::RequestIcons,
            ShellRequest::ReservePanelSpace => ShellRequest::ReservePanelSpace,
            ShellRequest::DismissMenu => ShellRequest::DismissMenu,
            ShellRequest::Notification(notification) => ShellRequest::Notification(notification),
            ShellRequest::WorkspaceSwitcher(switcher_message) => {
                ShellRequest::WorkspaceSwitcher(switcher_message)
            }
            ShellRequest::WindowPreference(preference) => {
                ShellRequest::WindowPreference(preference)
            }
            ShellRequest::SendTrayCommand(command) => ShellRequest::SendTrayCommand(command),
            ShellRequest::AppLauncher(launcher_message) => {
                ShellRequest::AppLauncher(launcher_message)
            }
            ShellRequest::ApplyAppearancePreset(preset) => {
                ShellRequest::ApplyAppearancePreset(preset)
            }
            ShellRequest::ScreenOffOverride(screen_off) => {
                ShellRequest::ScreenOffOverride(screen_off)
            }
            ShellRequest::HoverCard(hover) => ShellRequest::HoverCard(hover),
            ShellRequest::InspectRow(key) => ShellRequest::InspectRow(key),
        }
    }
}
