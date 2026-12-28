use std::time::Duration;

use sottomano_compositor_model::{
    compositor_requests::CompositorRequest, compositor_styling_model::CompositorRulesRendering,
};
use sottomano_shell_themes::{shell_themes::ShellTheme, theme_store::StoredTheme};
use sottomano_surfaces::{
    hover_cards::{HoverCardMessage, hover_card_body::shown_hover_card::AlertWatch},
    indicator_keys::menu_behaviour_indicators::MenuBehaviourIndicatorKey,
    node_paths::IndicatorPath,
    notification_toasts::{ongoing_toast::ToastPanelPin, toast_messages::NotificationMessage},
    window_list::window_preferences::WindowPreferenceMessage,
    workspace_switcher::switcher_state::WorkspaceSwitcherMessage,
};
use sottomano_system_commands::{
    desktop_windows_apps::status_notifier_tray_activation::TrayCommand,
    login_session_presence::logind_session_commands::SystemServiceAction,
};
use sottomano_system_readings::{
    desktop_notifications::{appearance_requests::AppearanceStatus, quiet_requests::QuietStatus},
    system_protocol_clients::bus_connection_lifecycle::MessageBus,
};

use crate::group_indicators::app_window_focus::AppWindowFocus;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenOffOverride {
    QuietHours(Duration),
    FollowsSlider,
}

pub enum ShellRequest<Message> {
    FocusAppWindow(AppWindowFocus<Message>),
    Compositor(CompositorRequest),
    CompositorLogged(CompositorRequest),
    SystemServiceAction(SystemServiceAction),
    ReconnectBus(MessageBus),
    RenderCompositorRules(CompositorRulesRendering),
    ReservePanelSpace,
    DismissMenu,
    Notification(NotificationMessage),
    WorkspaceSwitcher(WorkspaceSwitcherMessage),
    WindowPreference(WindowPreferenceMessage),
    SendTrayCommand(TrayCommand),
    ChooseShellTheme(ShellTheme),
    AdoptStoredTheme(StoredTheme),
    ScreenOffOverride(ScreenOffOverride),
    QuietStatus(QuietStatus),
    AppearanceStatus(AppearanceStatus),
    HoverCard(HoverCardMessage),
    InspectRow(IndicatorPath),
    SwitchMenuBehaviour(MenuBehaviourIndicatorKey),
    PanelPinChanged {
        indicator: IndicatorPath,
        panel_pin: ToastPanelPin,
    },
    AlertWatchChanged {
        indicator: IndicatorPath,
        watch: AlertWatch,
    },
}

impl<Message> ShellRequest<Message> {
    pub fn map<Lifted>(self, lift: impl Fn(Message) -> Lifted) -> ShellRequest<Lifted> {
        match self {
            ShellRequest::FocusAppWindow(focus) => ShellRequest::FocusAppWindow(AppWindowFocus {
                owner: focus.owner,
                unmatched: lift(focus.unmatched),
            }),
            ShellRequest::Compositor(request) => ShellRequest::Compositor(request),
            ShellRequest::CompositorLogged(request) => ShellRequest::CompositorLogged(request),
            ShellRequest::SystemServiceAction(service_action) => {
                ShellRequest::SystemServiceAction(service_action)
            }
            ShellRequest::ReconnectBus(bus) => ShellRequest::ReconnectBus(bus),
            ShellRequest::RenderCompositorRules(rendering) => {
                ShellRequest::RenderCompositorRules(rendering)
            }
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
            ShellRequest::ChooseShellTheme(theme) => ShellRequest::ChooseShellTheme(theme),
            ShellRequest::AdoptStoredTheme(stored_theme) => {
                ShellRequest::AdoptStoredTheme(stored_theme)
            }
            ShellRequest::ScreenOffOverride(screen_off) => {
                ShellRequest::ScreenOffOverride(screen_off)
            }
            ShellRequest::QuietStatus(status) => ShellRequest::QuietStatus(status),
            ShellRequest::AppearanceStatus(status) => ShellRequest::AppearanceStatus(status),
            ShellRequest::HoverCard(hover) => ShellRequest::HoverCard(hover),
            ShellRequest::InspectRow(key) => ShellRequest::InspectRow(key),
            ShellRequest::SwitchMenuBehaviour(key) => ShellRequest::SwitchMenuBehaviour(key),
            ShellRequest::PanelPinChanged {
                indicator,
                panel_pin,
            } => ShellRequest::PanelPinChanged {
                indicator,
                panel_pin,
            },
            ShellRequest::AlertWatchChanged { indicator, watch } => {
                ShellRequest::AlertWatchChanged { indicator, watch }
            }
        }
    }
}
