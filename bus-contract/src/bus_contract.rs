pub const BUS_NAME: &str = "work.sottomano";
pub const TERMINAL_COMMAND_REPORTS_PATH: &str = "/work/sottomano/TerminalCommandReports";
pub const PANEL_MENU_HINTS_PATH: &str = "/work/sottomano/PanelMenuHints";
pub const TERMINAL_LAUNCHER_PATH: &str = "/work/sottomano/TerminalLauncher";
pub const BROWSER_LAUNCHER_PATH: &str = "/work/sottomano/BrowserLauncher";
pub const BROWSER_PAGE_REPORTS_PATH: &str = "/work/sottomano/BrowserPageReports";
pub const WINDOW_NOTIFICATIONS_PATH: &str = "/work/sottomano/WindowNotifications";
pub const NOTIFICATION_QUIET_MODE_PATH: &str = "/work/sottomano/NotificationQuietMode";
pub const COLOR_SCHEME_SWITCH_PATH: &str = "/work/sottomano/ColorSchemeSwitch";

pub const BROWSER_LAUNCHER_INTERFACE: &str = "work.sottomano.BrowserLauncher1";
pub const BROWSER_PAGE_REPORTS_INTERFACE: &str = "work.sottomano.BrowserPageReports1";
pub const COLOR_SCHEME_SWITCH_INTERFACE: &str = "work.sottomano.ColorSchemeSwitch1";
pub const NOTIFICATION_QUIET_MODE_INTERFACE: &str = "work.sottomano.NotificationQuietMode1";
pub const PANEL_MENU_HINTS_INTERFACE: &str = "work.sottomano.PanelMenuHints1";
pub const TERMINAL_COMMAND_REPORTS_INTERFACE: &str = "work.sottomano.TerminalCommandReports1";
pub const TERMINAL_LAUNCHER_INTERFACE: &str = "work.sottomano.TerminalLauncher1";
pub const WINDOW_NOTIFICATIONS_INTERFACE: &str = "work.sottomano.WindowNotifications1";

#[derive(Debug, Clone, PartialEq, zbus::DBusError)]
#[zbus(prefix = "work.sottomano.Error")]
pub enum ControlCallRefusal {
    #[zbus(error)]
    ZBus(zbus::Error),
    CallerOnRemoteLogin,
    CallerProcessUnknown,
    CallerHasNoParentShell,
    CallerHasNoParentBrowser,
    TabsUndecodable,
    CallerHasNoBusName,
    ShellStopped,
    QuietEndNotLocalTime,
}
