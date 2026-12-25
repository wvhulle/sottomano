use std::{collections::HashMap, path::PathBuf, sync::Arc};

use iced::{Vector, time::Instant, window::Id};
use iced_exwlshell::{actions::RegionActionCB, to_layer_message};
use sottomano_app_integration::{
    browser::firefox::favicons::RawFavicon, shell_integration::shell_reports::ShellIntegrationEvent,
};
use sottomano_compositor_model::{
    compositor_output_facts,
    compositor_requests::{CompositorRequest, CompositorRequestFailure},
    compositor_window_state::CompositorUpdate,
};
use sottomano_panel_menus::{
    group_events::GroupEvent,
    indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::{menu_routing::PanelMenusMessage, window_menu_bar::WindowMenuBarMessage},
};
use sottomano_panel_nodes::{
    app_launcher_menu::AppLauncherMessage, group_indicators::group_notices::ShellNotice,
    group_menus::group_menu_state::GroupMenuMessage,
};
use sottomano_surfaces::{
    background_runtime::layer_surfaces::SurfaceRequest,
    desktop_panels::panel_slot_drag::DragMessage,
    hover_cards::{
        HoverCardMessage, PopupKind, PopupMessage,
        menu_key_hints::{HintLetterPress, HintModifiers},
    },
    icon_catalog::drawable_icon_catalog::CatalogMessage,
    notification_toasts::{toast_messages::NotificationMessage, typing_under_cards::TypingSignal},
    window_list::{OutputWindowsMessage, window_preferences::WindowPreferenceMessage},
    workspace_switcher::{WorkspacesMessage, switcher_state::WorkspaceSwitcherMessage},
};
use sottomano_system_readings::{
    desktop_notifications::{
        appearance_requests::{AppearanceRequest, AppearanceStatusPublisher},
        quiet_requests::{QuietRequest, QuietStatusPublisher},
    },
    desktop_windows_apps::{
        app_launch_history::Launch, desktop_entries::DesktopEntries,
        terminal_pairing::PairingRefresh,
    },
    source_loops::ChangeWatchFailure,
    system_protocol_clients::{
        bus_connection_lifecycle::{BusEvent, MessageBus},
        dbus_desktop_buses::{SessionBus, SystemBus},
    },
    theme_icons::icon_theme_setting::IconThemeSettingError,
};
use sottomano_toml_config::{Config, LoadError, screen_edges::Position};

use crate::screen_outputs::edge_reveal::EdgeCrossing;

#[derive(Debug, Clone)]
pub enum OutputChange {
    Connected(String),
    Rearranged,
    Disconnected(String),
    Unavailable(String),
}

#[to_layer_message(multi)]
#[derive(Debug)]
pub enum Message {
    PanelMenus(PanelMenusMessage),
    NodeStates(GroupMenuMessage),
    WindowMenuBar(WindowMenuBarMessage),
    ConfigFileChanged(Result<(), ChangeWatchFailure>),
    ConfigLoaded(Result<Box<Config>, Arc<LoadError>>),
    OutputWindows(OutputWindowsMessage),
    AppLauncher(AppLauncherMessage),
    TrackerLoaded(Vec<Launch>),
    DesktopEntriesLoaded(Arc<DesktopEntries>),
    IconCatalog(CatalogMessage),
    FaviconsResolved(HashMap<String, RawFavicon>),
    Compositor(CompositorUpdate),
    WindowPairingRefreshed(PairingRefresh),
    ShellIntegration(ShellIntegrationEvent),
    TerminalProgramMissing(PathBuf),
    Redraw,
    WindowClosed(Id),
    SurfacePressed(Id),
    MenuHintModifiers(HintModifiers),
    HintLetterPressed(HintLetterPress),
    HoverCardHideElapsed(PopupKind),
    EdgeHideElapsed {
        window: Id,
        position: Position,
        lingering_since: Instant,
    },
    HoverCardFadeElapsed,
    TypingUnderCards(TypingSignal),
    Notification(NotificationMessage),
    ShellNotices(Vec<ShellNotice>),
    NotificationServerFailed(zbus::Error),
    QuietRequested(QuietRequest),
    QuietStatusPublisherReady(QuietStatusPublisher),
    AppearanceRequested(AppearanceRequest),
    AppearanceStatusPublisherReady(AppearanceStatusPublisher),
    BusPeerLeft(String),
    OutputsResolved(HashMap<String, compositor_output_facts::OutputInfo>),
    Output(OutputChange),
    ReloadDesktopEntries,
    IconThemeChanged(Result<String, IconThemeSettingError>),
    PointerDrag(DragMessage),
    CompositorRequestFailed(CompositorRequestFailure),
    WorkspaceSwitcher(WorkspaceSwitcherMessage),
    WindowPreference(WindowPreferenceMessage),
    SessionBusConnection(BusEvent<SessionBus>),
    SystemBusConnection(BusEvent<SystemBus>),
    ReconnectBus(MessageBus),
    Interaction(ShellInteraction),
}

impl From<HoverCardMessage> for Message {
    fn from(message: HoverCardMessage) -> Self {
        Message::Interaction(ShellInteraction::from(message))
    }
}

impl From<SurfaceRequest> for Message {
    fn from(surface_request: SurfaceRequest) -> Self {
        match surface_request {
            SurfaceRequest::Open { settings, surface } => Message::NewLayerShell {
                settings,
                id: surface,
            },
            SurfaceRequest::Close { surface } => Message::RemoveWindow(surface),
            SurfaceRequest::InputRegions { surface, regions } => Message::SetInputRegion {
                id: surface,
                callback: RegionActionCB::new(move |region| {
                    regions
                        .iter()
                        .filter(|rectangle| rectangle.width > 0.0 && rectangle.height > 0.0)
                        .for_each(|rectangle| {
                            let _ = region.add(
                                rectangle.x as i32,
                                rectangle.y as i32,
                                rectangle.width.ceil() as i32,
                                rectangle.height.ceil() as i32,
                            );
                        });
                }),
            },
            SurfaceRequest::KeyboardInteractivity {
                surface,
                interactivity,
            } => Message::KeyboardInteractivityChange {
                id: surface,
                keyboard_interactivity: interactivity,
            },
            SurfaceRequest::ActivationToken { surface, sink } => {
                Message::RequestActivationToken { id: surface, sink }
            }
        }
    }
}

impl From<NotificationMessage> for Message {
    fn from(notification: NotificationMessage) -> Self {
        Message::Notification(notification)
    }
}

impl From<CompositorRequestFailure> for Message {
    fn from(failure: CompositorRequestFailure) -> Self {
        Message::CompositorRequestFailed(failure)
    }
}

#[derive(Debug, Clone)]
pub struct PanelSurfaceOrigin {
    pub surface: Id,
    pub position: Position,
    pub origin_in_overlay: Vector,
    pub band_height: f32,
}

#[derive(Debug, Clone)]
pub enum ShellInteraction {
    Group(IndicatorGroupInteraction),
    PanelMenusOnSurface {
        origin: PanelSurfaceOrigin,
        message: PanelMenusMessage,
    },
    Popup(PopupMessage),
    Notification(NotificationMessage),
    DismissPressed,
    PointerLeftSurface,
    SidebarWidthChanged {
        window: Id,
        width: f32,
    },
    EdgePointer {
        window: Id,
        position: Position,
        crossing: EdgeCrossing,
    },
    Workspaces(WorkspacesMessage),
    SurfaceRequest(SurfaceRequest),
    CompositorRequested(CompositorRequest),
    CompositorRequestFailed(CompositorRequestFailure),
}

impl From<ShellInteraction> for Message {
    fn from(interaction: ShellInteraction) -> Self {
        Message::Interaction(interaction)
    }
}

impl From<GroupMenuMessage> for ShellInteraction {
    fn from(menu_message: GroupMenuMessage) -> Self {
        ShellInteraction::Group(IndicatorGroupInteraction::GroupMenus(menu_message))
    }
}

impl From<IndicatorGroupInteraction> for Message {
    fn from(group_interaction: IndicatorGroupInteraction) -> Self {
        Message::Interaction(ShellInteraction::Group(group_interaction))
    }
}

impl From<IndicatorGroupInteraction> for ShellInteraction {
    fn from(group_interaction: IndicatorGroupInteraction) -> Self {
        ShellInteraction::Group(group_interaction)
    }
}

impl From<WorkspacesMessage> for ShellInteraction {
    fn from(workspaces_message: WorkspacesMessage) -> Self {
        match workspaces_message {
            WorkspacesMessage::HoverCard(hover_card) => ShellInteraction::from(hover_card),
            other_message => ShellInteraction::Workspaces(other_message),
        }
    }
}

impl From<SurfaceRequest> for ShellInteraction {
    fn from(surface_request: SurfaceRequest) -> Self {
        ShellInteraction::SurfaceRequest(surface_request)
    }
}

impl From<NotificationMessage> for ShellInteraction {
    fn from(notification: NotificationMessage) -> Self {
        ShellInteraction::Notification(notification)
    }
}

impl From<CompositorRequestFailure> for ShellInteraction {
    fn from(failure: CompositorRequestFailure) -> Self {
        ShellInteraction::CompositorRequestFailed(failure)
    }
}

impl From<CompositorRequest> for ShellInteraction {
    fn from(request: CompositorRequest) -> Self {
        ShellInteraction::CompositorRequested(request)
    }
}

impl From<HoverCardMessage> for ShellInteraction {
    fn from(message: HoverCardMessage) -> Self {
        ShellInteraction::Popup(PopupMessage::HoverCard(message))
    }
}

impl From<GroupEvent> for ShellInteraction {
    fn from(event: GroupEvent) -> Self {
        match event {
            GroupEvent::Interaction(interaction) => ShellInteraction::Group(interaction),
            GroupEvent::Popup(popup) => ShellInteraction::Popup(popup),
        }
    }
}

impl From<PopupMessage> for ShellInteraction {
    fn from(popup_message: PopupMessage) -> Self {
        ShellInteraction::Popup(popup_message)
    }
}
