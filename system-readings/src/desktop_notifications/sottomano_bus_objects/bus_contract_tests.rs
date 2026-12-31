use std::{os::unix::net::UnixStream, sync::Arc};

use sottomano_app_integration::shell_integration::shell_reports::ShellIntegrationEvent;
use sottomano_bus_contract::{
    browser_launcher::BrowserLauncher1Proxy,
    browser_page_reports::{BrowserPageReports1Proxy, NewTabPlacement, NewWindowPage},
    bus_contract::{
        BROWSER_LAUNCHER_INTERFACE, BROWSER_LAUNCHER_PATH, BROWSER_PAGE_REPORTS_INTERFACE,
        BROWSER_PAGE_REPORTS_PATH, BUS_NAME, COLOR_SCHEME_SWITCH_INTERFACE,
        COLOR_SCHEME_SWITCH_PATH, ControlCallRefusal, NOTIFICATION_QUIET_MODE_INTERFACE,
        NOTIFICATION_QUIET_MODE_PATH, PANEL_MENU_HINTS_INTERFACE, PANEL_MENU_HINTS_PATH,
        TERMINAL_COMMAND_REPORTS_INTERFACE, TERMINAL_COMMAND_REPORTS_PATH,
        TERMINAL_LAUNCHER_INTERFACE, TERMINAL_LAUNCHER_PATH, WINDOW_NOTIFICATIONS_INTERFACE,
        WINDOW_NOTIFICATIONS_PATH,
    },
    color_scheme_switch::{ColorSchemeReading, ColorSchemeSwitch1Proxy},
    notification_quiet_mode::{NotificationQuietMode1Proxy, QuietState},
    panel_menu_hints::PanelMenuHints1Proxy,
    terminal_command_reports::TerminalCommandReports1Proxy,
    terminal_launcher::TerminalLauncher1Proxy,
    window_notifications::WindowNotifications1Proxy,
};
use sottomano_toml_config::browser_windows::BrowserWindowsConfig;
use tokio::sync::mpsc;
use zbus::{
    Connection, Guid, connection::Builder, fdo::IntrospectableProxy, object_server::Interface,
    proxy::CacheProperties,
};

use super::{
    BrowserLauncher, BrowserPageReports, ColorSchemeSwitch, NotificationQuietMode, PanelMenuHints,
    TerminalCommandReports, TerminalLauncher, WindowNotifications,
};
use crate::desktop_notifications::{
    appearance_requests::AppearanceStatus, quiet_requests::QuietStatus,
};

struct PeerConnections {
    client: Connection,
    server: Connection,
}

async fn peer_connections() -> PeerConnections {
    let (server_stream, client_stream) = UnixStream::pair().expect("a unix socket pair opens");
    let (server, client) = tokio::try_join!(
        Builder::unix_stream(server_stream)
            .server(Guid::generate())
            .p2p()
            .build(),
        Builder::unix_stream(client_stream).p2p().build(),
    )
    .expect("the peers authenticate");
    PeerConnections { client, server }
}

async fn served_peer<BusObject: Interface>(
    object_path: &str,
    bus_object: BusObject,
) -> PeerConnections {
    let peer = peer_connections().await;
    peer.serve(object_path, bus_object).await;
    peer
}

impl PeerConnections {
    async fn serve<BusObject: Interface>(&self, object_path: &str, bus_object: BusObject) {
        let displaced_object = self
            .server
            .object_server()
            .at(object_path, bus_object)
            .await
            .expect("the object path is valid");
        assert!(
            displaced_object.is_none(),
            "nothing else is served at the object path"
        );
    }
}

async fn introspected_interface_names(peer: &PeerConnections, object_path: &str) -> Vec<String> {
    let introspection = IntrospectableProxy::builder(&peer.client)
        .destination(BUS_NAME)
        .path(object_path)
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .expect("the introspection proxy builds")
        .introspect()
        .await
        .expect("the served object introspects");
    zbus_xml::Node::from_reader(introspection.as_bytes())
        .expect("the introspection is valid xml")
        .interfaces()
        .iter()
        .map(|interface| interface.name().to_string())
        .collect()
}

#[tokio::test]
async fn terminal_launcher_answers_on_its_contract_interface() {
    let (events, _event_receiver) = mpsc::channel(1);
    let peer = served_peer(TERMINAL_LAUNCHER_PATH, TerminalLauncher { events }).await;
    let launcher = TerminalLauncher1Proxy::builder(&peer.client)
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .expect("the proxy builds");
    assert_eq!(launcher.open().await, Ok(()));
    assert!(
        introspected_interface_names(&peer, TERMINAL_LAUNCHER_PATH)
            .await
            .contains(&TERMINAL_LAUNCHER_INTERFACE.to_owned())
    );
}

#[tokio::test]
async fn browser_launcher_answers_on_its_contract_interface() {
    let (events, mut event_receiver) = mpsc::channel(3);
    let peer = served_peer(BROWSER_LAUNCHER_PATH, BrowserLauncher { events }).await;
    let launcher = BrowserLauncher1Proxy::builder(&peer.client)
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .expect("the proxy builds");
    assert_eq!(launcher.open().await, Ok(()));
    assert_eq!(launcher.open_address("https://example.org/").await, Ok(()));
    assert_eq!(launcher.reopen().await, Ok(()));
    assert!(matches!(
        event_receiver.recv().await,
        Some(ShellIntegrationEvent::BrowserRequested(
            NewWindowPage::Blank
        ))
    ));
    assert!(matches!(
        event_receiver.recv().await,
        Some(ShellIntegrationEvent::BrowserRequested(NewWindowPage::Address { url }))
            if url == "https://example.org/"
    ));
    assert!(matches!(
        event_receiver.recv().await,
        Some(ShellIntegrationEvent::BrowserReopenRequested)
    ));
    assert!(
        introspected_interface_names(&peer, BROWSER_LAUNCHER_PATH)
            .await
            .contains(&BROWSER_LAUNCHER_INTERFACE.to_owned())
    );
}

#[tokio::test]
async fn panel_menu_hints_answer_on_their_contract_interface() {
    let (events, _event_receiver) = mpsc::channel(1);
    let peer = served_peer(PANEL_MENU_HINTS_PATH, PanelMenuHints { events }).await;
    let menu_hints = PanelMenuHints1Proxy::builder(&peer.client)
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .expect("the proxy builds");
    assert_eq!(menu_hints.show().await, Ok(()));
    assert!(
        introspected_interface_names(&peer, PANEL_MENU_HINTS_PATH)
            .await
            .contains(&PANEL_MENU_HINTS_INTERFACE.to_owned())
    );
}

#[tokio::test]
async fn color_scheme_switch_answers_on_its_contract_interface() {
    let (requests, _request_receiver) = mpsc::channel(1);
    let switch_object = ColorSchemeSwitch {
        requests,
        bus_proxy: Arc::default(),
        login_sessions: Arc::default(),
        status: AppearanceStatus::default(),
    };
    let peer = served_peer(COLOR_SCHEME_SWITCH_PATH, switch_object).await;
    let color_scheme_switch = ColorSchemeSwitch1Proxy::builder(&peer.client)
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .expect("the proxy builds");
    assert_eq!(color_scheme_switch.toggle_scheme().await, Ok(()));
    assert_eq!(
        color_scheme_switch
            .scheme()
            .await
            .expect("the scheme reads"),
        ColorSchemeReading::Unread
    );
    assert!(
        introspected_interface_names(&peer, COLOR_SCHEME_SWITCH_PATH)
            .await
            .contains(&COLOR_SCHEME_SWITCH_INTERFACE.to_owned())
    );
}

#[tokio::test]
async fn notification_quiet_mode_refuses_a_hold_without_a_bus_name() {
    let (requests, _request_receiver) = mpsc::channel(1);
    let quiet_object = NotificationQuietMode {
        requests,
        bus_proxy: Arc::default(),
        login_sessions: Arc::default(),
        status: QuietStatus::default(),
    };
    let peer = served_peer(NOTIFICATION_QUIET_MODE_PATH, quiet_object).await;
    let quiet_mode = NotificationQuietMode1Proxy::builder(&peer.client)
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .expect("the proxy builds");
    assert_eq!(
        quiet_mode.hold().await,
        Err(ControlCallRefusal::CallerHasNoBusName)
    );
    assert_eq!(
        quiet_mode.set_until_schedule_edge(QuietState::Quiet).await,
        Ok(())
    );
    assert!(
        introspected_interface_names(&peer, NOTIFICATION_QUIET_MODE_PATH)
            .await
            .contains(&NOTIFICATION_QUIET_MODE_INTERFACE.to_owned())
    );
}

#[tokio::test]
async fn terminal_command_reports_refuse_an_unknown_caller() {
    let (events, _event_receiver) = mpsc::channel(1);
    let peer = peer_connections().await;
    let reports_object = TerminalCommandReports {
        connection: peer.server.clone(),
        events,
        bus_proxy: Arc::default(),
        login_sessions: Arc::default(),
    };
    peer.serve(TERMINAL_COMMAND_REPORTS_PATH, reports_object)
        .await;
    let command_reports = TerminalCommandReports1Proxy::builder(&peer.client)
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .expect("the proxy builds");
    assert_eq!(
        command_reports.report_prompt("nu", "/tmp").await,
        Err(ControlCallRefusal::CallerProcessUnknown)
    );
    assert!(
        introspected_interface_names(&peer, TERMINAL_COMMAND_REPORTS_PATH)
            .await
            .contains(&TERMINAL_COMMAND_REPORTS_INTERFACE.to_owned())
    );
}

#[tokio::test]
async fn browser_page_reports_refuse_undecodable_tabs() {
    let (events, _event_receiver) = mpsc::channel(1);
    let peer = peer_connections().await;
    let reports_object = BrowserPageReports {
        connection: peer.server.clone(),
        events,
        bus_proxy: Arc::default(),
        login_sessions: Arc::default(),
        browser_windows: BrowserWindowsConfig {
            new_tab_placement: NewTabPlacement::OwnWindow,
        },
        shell_version: "1.2.3",
    };
    peer.serve(BROWSER_PAGE_REPORTS_PATH, reports_object).await;
    let page_reports = BrowserPageReports1Proxy::builder(&peer.client)
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .expect("the proxy builds");
    assert_eq!(
        page_reports.new_tab_placement().await,
        Ok(NewTabPlacement::OwnWindow)
    );
    assert_eq!(page_reports.shell_version().await, Ok("1.2.3".to_owned()));
    assert_eq!(
        page_reports.report_open_tabs("not json").await,
        Err(ControlCallRefusal::TabsUndecodable)
    );
    assert_eq!(
        page_reports.report_open_tabs("[]").await,
        Err(ControlCallRefusal::CallerProcessUnknown)
    );
    assert!(
        introspected_interface_names(&peer, BROWSER_PAGE_REPORTS_PATH)
            .await
            .contains(&BROWSER_PAGE_REPORTS_INTERFACE.to_owned())
    );
}

#[tokio::test]
async fn window_notifications_answer_on_their_contract_interface() {
    let (events, _event_receiver) = mpsc::channel(1);
    let peer = peer_connections().await;
    let notifications_object = WindowNotifications {
        connection: peer.server.clone(),
        issued_ids: Arc::default(),
        events,
        bus_proxy: Arc::default(),
        login_sessions: Arc::default(),
    };
    peer.serve(WINDOW_NOTIFICATIONS_PATH, notifications_object)
        .await;
    let notifications = WindowNotifications1Proxy::builder(&peer.client)
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .expect("the proxy builds");
    assert_eq!(notifications.close_tagged("cargo", "build").await, Ok(()));
    assert!(
        introspected_interface_names(&peer, WINDOW_NOTIFICATIONS_PATH)
            .await
            .contains(&WINDOW_NOTIFICATIONS_INTERFACE.to_owned())
    );
}
