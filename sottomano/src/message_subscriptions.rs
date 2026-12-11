use corredo::transitions::MotionState;
use iced::{
    Subscription,
    event::listen_with,
    futures::Stream,
    keyboard::{Event as KeyboardEvent, Key, key::Named},
    mouse::Event,
    time::every,
    window::{close_events, frames},
};
use iced_wayland_subscriber::output::{self, OutputEvent};
use sottomano_app_integration::terminal;
use sottomano_compositors::compositor_connection;
use sottomano_surfaces::{
    hover_cards::HoverCardMessage,
    notification_toasts::{
        toast_messages::NotificationMessage, typing_under_cards::CardVisibility,
    },
};
use sottomano_system_readings::{
    desktop_notifications::{freedesktop_notification_server, notification_data::ServedBusEvent},
    desktop_windows_apps::{desktop_entry_changes, firefox_favicon_lookup},
    system_protocol_clients::{
        dbus_desktop_buses::desktop_bus_events,
        inotify_directory_changes::{WatchTarget, changes},
        protocol_peer_reconnects::subscribed,
    },
    theme_icons::icon_theme_setting::{fallback_icon_theme, icon_theme_changes},
};
use sottomano_toml_config::output_windows::{TerminalAgentUse, WindowAgentsConfig};

use crate::{
    desktop_shell::{DesktopShell, WaylandLink},
    panel_contents::PanelContents,
    shell_message::{Message, OutputChange},
};

fn outputs(wayland: &WaylandLink) -> Subscription<Message> {
    let WaylandLink::Connected(connection) = wayland else {
        return Subscription::none();
    };
    output::listen(connection.clone()).filter_map(|event| {
        match event {
            OutputEvent::Insert(info) => info.name.clone().map(OutputChange::Connected),
            OutputEvent::Changed(_) => Some(OutputChange::Rearranged),
            OutputEvent::Removed(info) => info.name.clone().map(OutputChange::Disconnected),
            OutputEvent::Stop(e) => Some(OutputChange::Unavailable(e.to_string())),
        }
        .map(Message::Output)
    })
}

pub fn subscription(state: &DesktopShell) -> Subscription<Message> {
    let animation = if state.notifications.motion(state.clock.instant) == MotionState::Moving
        || state
            .typing_under_cards
            .background_motion(state.clock.instant)
            == MotionState::Moving
        || state
            .panel_contents
            .output_windows
            .window_list
            .workspace_slide_motion(state.clock.instant)
            == MotionState::Moving
    {
        frames().map(|_| Message::Redraw)
    } else {
        Subscription::none()
    };
    let hover_card_fade = if state.hover_card.tooltip.transition.hiding_since().is_some()
        || state.hover_card.menu.transition.hiding_since().is_some()
    {
        every(state.config.overlay_surfaces.surface_morph_duration)
            .map(|_| Message::HoverCardFadeElapsed)
    } else {
        Subscription::none()
    };

    Subscription::batch([
        outputs(&state.wayland),
        Subscription::run_with(state.config_file.clone(), |config_file| {
            changes(vec![WatchTarget::WrittenFile(config_file.path.clone())])
        })
        .map(Message::ConfigFileChanged),
        PanelContents::subscription(),
        state
            .panel_contents
            .panel_menus
            .subscription(&state.config)
            .map(Message::PanelMenus),
        Subscription::run(desktop_bus_events).map(Message::DesktopBus),
        state.desktop_buses.connected_buses().map_or_else(
            || Subscription::run(fallback_icon_theme).map(Message::IconThemeChanged),
            |buses| {
                Subscription::batch([
                    state
                        .panel_contents
                        .desktop_bus_subscription(buses, state.window_menu_bar_presence()),
                    Subscription::run_with(buses.clone(), |buses| {
                        icon_theme_changes(&buses.session)
                    })
                    .map(Message::IconThemeChanged),
                ])
            },
        ),
        close_events().map(Message::WindowClosed),
        listen_with(|event, _status, window| match event {
            iced::Event::Mouse(Event::CursorLeft) => Some(Message::PointerLeft),
            iced::Event::Mouse(Event::ButtonPressed(_)) => Some(Message::SurfacePressed(window)),
            iced::Event::Keyboard(KeyboardEvent::KeyPressed {
                key: Key::Named(Named::Escape),
                ..
            }) => Some(Message::from(HoverCardMessage::DismissHeldOpen)),
            _ => None,
        }),
        Subscription::run(desktop_entry_changes::catalog_file_changes)
            .map(|()| Message::ReloadDesktopEntries),
        Subscription::run(firefox_favicon_lookup::profile_changes)
            .map(Message::FirefoxProfileChanged),
        compositor_subscription(),
        window_process_subscription(&state.config.output_windows.agents),
        notifications_subscription(),
        state
            .typing_under_cards
            .subscription(
                if state.notifications.live.is_empty() {
                    CardVisibility::Hidden
                } else {
                    CardVisibility::Shown
                },
                &state.config.overlay_surfaces,
            )
            .map(Message::TypingUnderCards),
        animation,
        hover_card_fade,
        state.pointer_drag_subscription(),
        state
            .notifications
            .expiry_subscription()
            .map(Message::Notification),
    ])
}

fn compositor_subscription() -> Subscription<Message> {
    use iced::futures::StreamExt;
    Subscription::run(|| compositor_connection::compositor_updates().map(Message::Compositor))
}

fn window_process_subscription(agents: &WindowAgentsConfig) -> Subscription<Message> {
    if [agents.kitty, agents.wezterm, agents.pty_shells].contains(&TerminalAgentUse::Enabled) {
        Subscription::run_with(agents.clone(), |agents| {
            terminal::window_pairings(agents.clone())
        })
        .map(Message::WindowProcessesPaired)
    } else {
        Subscription::none()
    }
}

fn notifications_subscription() -> Subscription<Message> {
    use iced::futures::StreamExt;
    Subscription::run(|| {
        subscribed((), |()| served_desktop_bus())
            .map(|served| served.unwrap_or_else(Message::NotificationServerFailed))
    })
}

async fn served_desktop_bus() -> zbus::Result<impl Stream<Item = zbus::Result<Message>>> {
    use iced::futures::{StreamExt, stream};
    let (bus_events, signals) = freedesktop_notification_server::serve().await?;
    Ok(
        stream::iter([Message::Notification(NotificationMessage::Connected(
            signals,
        ))])
        .chain(bus_events.map(|bus_event| match bus_event {
            ServedBusEvent::Notification(server_event) => {
                Message::Notification(NotificationMessage::from(server_event))
            }
            ServedBusEvent::Shell(shell_event) => Message::ShellIntegration(shell_event),
            ServedBusEvent::Quiet(quiet_request) => Message::QuietRequested(quiet_request),
            ServedBusEvent::QuietStatusPublisherReady(publisher) => {
                Message::QuietStatusPublisherReady(publisher)
            }
            ServedBusEvent::Appearance(appearance_request) => {
                Message::AppearanceRequested(appearance_request)
            }
            ServedBusEvent::AppearanceStatusPublisherReady(publisher) => {
                Message::AppearanceStatusPublisherReady(publisher)
            }
            ServedBusEvent::PeerLeft(peer_name) => Message::BusPeerLeft(peer_name),
        }))
        .map(Ok),
    )
}
