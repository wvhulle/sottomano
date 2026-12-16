mod browser_launcher;
mod browser_page_reports;
mod color_scheme_switch;
mod notification_quiet_mode;
mod panel_menu_hints;
mod terminal_command_reports;
mod terminal_launcher;
mod window_notifications;

pub use self::browser_page_reports::request_browser_tab_mute;

pub(crate) use self::{
    browser_launcher::BrowserLauncher,
    browser_page_reports::BrowserPageReports,
    color_scheme_switch::ColorSchemeSwitch, notification_quiet_mode::NotificationQuietMode,
    panel_menu_hints::PanelMenuHints, terminal_command_reports::TerminalCommandReports,
    terminal_launcher::TerminalLauncher, window_notifications::WindowNotifications,
};
