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
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_panel_nodes::group_indicators::node_tree::BusLink;
use sottomano_surfaces::{
    hover_cards::{
        HoverCardMessage,
        menu_key_hints::{HintLetterPress, HintModifiers, hinted_topic},
    },
    notification_toasts::{
        toast_messages::NotificationMessage, typing_under_cards::CardVisibility,
    },
};
use sottomano_system_readings::{
    desktop_notifications::{freedesktop_notification_server, notification_data::ServedBusEvent},
    desktop_windows_apps::{desktop_entry_changes, firefox_favicon_lookup},
    system_protocol_clients::{
        bus_connection_lifecycle::{session_bus_connection, system_bus_connection},
        dbus_desktop_buses::SessionBus,
        inotify_directory_changes::{WatchTarget, changes},
    },
    theme_icons::icon_theme_setting::icon_theme_changes,
};

use crate::{
    desktop_shell::{DesktopShell, WaylandLink},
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

pub fn subscription<Backend: CompositorBackend>(
    state: &DesktopShell<Backend>,
) -> Subscription<Message> {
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
        state
            .panel_contents
            .panel_menus
            .subscription(&state.config)
            .map(Message::PanelMenus),
        bus_subscriptions(state),
        close_events().map(Message::WindowClosed),
        listen_with(|event, _status, window| match event {
            iced::Event::Mouse(Event::CursorLeft) => Some(Message::PointerLeft),
            iced::Event::Mouse(Event::ButtonPressed(_)) => Some(Message::SurfacePressed(window)),
            iced::Event::Keyboard(KeyboardEvent::KeyPressed {
                key: Key::Named(Named::Escape),
                ..
            }) => Some(Message::from(HoverCardMessage::DismissHeldOpen)),
            iced::Event::Keyboard(KeyboardEvent::KeyPressed {
                key,
                physical_key,
                modifiers,
                ..
            }) => hinted_topic(&key, physical_key).map(|topic| {
                Message::HintLetterPressed(HintLetterPress {
                    topic,
                    modifiers: HintModifiers::from(modifiers),
                })
            }),
            iced::Event::Keyboard(KeyboardEvent::ModifiersChanged(modifiers)) => {
                Some(Message::MenuHintModifiers(HintModifiers::from(modifiers)))
            }
            _ => None,
        }),
        Subscription::run(desktop_entry_changes::catalog_file_changes)
            .map(|()| Message::ReloadDesktopEntries),
        Subscription::run(firefox_favicon_lookup::profile_changes)
            .map(Message::FirefoxProfileChanged),
        state.session_bus.subscription(notifications_subscription),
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

fn bus_subscriptions<Backend: CompositorBackend>(
    state: &DesktopShell<Backend>,
) -> Subscription<Message> {
    Subscription::batch([
        match state.session_bus {
            BusLink::ConnectionLost(_) => Subscription::none(),
            BusLink::Connecting | BusLink::Connected(_) => {
                Subscription::run(session_bus_connection).map(Message::SessionBusConnection)
            }
        },
        match state.system_bus {
            BusLink::ConnectionLost(_) => Subscription::none(),
            BusLink::Connecting | BusLink::Connected(_) => {
                Subscription::run(system_bus_connection).map(Message::SystemBusConnection)
            }
        },
        state.session_bus.subscription(|session_bus| {
            Subscription::batch([
                state
                    .panel_contents
                    .session_bus_subscription(&session_bus, state.window_menu_bar_presence()),
                Subscription::run_with(session_bus, |session_bus| {
                    icon_theme_changes(&session_bus.connection)
                })
                .map(Message::IconThemeChanged),
            ])
        }),
        state
            .system_bus
            .subscription(|system_bus| state.panel_contents.system_bus_subscription(&system_bus)),
    ])
}

fn notifications_subscription(session_bus: SessionBus) -> Subscription<Message> {
    use iced::futures::{StreamExt, TryFutureExt};
    Subscription::run_with(session_bus, |session_bus| {
        served_desktop_bus(session_bus.connection.clone())
            .try_flatten_stream()
            .map(|served| served.unwrap_or_else(Message::NotificationServerFailed))
    })
}

async fn served_desktop_bus(
    connection: zbus::Connection,
) -> zbus::Result<impl Stream<Item = zbus::Result<Message>>> {
    use iced::futures::{StreamExt, stream};
    let (bus_events, signals) = freedesktop_notification_server::serve(connection).await?;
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
