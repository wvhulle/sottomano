pub(crate) mod notification_hint_parsing;

use std::{collections::HashMap, sync::Arc};

use futures::{Stream, StreamExt, future, stream};
use sottomano_bus_contract::bus_contract::{
    BROWSER_LAUNCHER_PATH, BROWSER_PAGE_REPORTS_PATH, BUS_NAME, COLOR_SCHEME_SWITCH_PATH,
    NOTIFICATION_QUIET_MODE_PATH, PANEL_MENU_HINTS_PATH, TERMINAL_COMMAND_REPORTS_PATH,
    TERMINAL_LAUNCHER_PATH, WINDOW_NOTIFICATIONS_PATH,
};
use sottomano_toml_config::browser_windows::BrowserWindowsConfig;
use tokio::sync::{OnceCell, mpsc};
use tokio_stream::wrappers::ReceiverStream;
use zbus::{
    Connection, OwnedVariant,
    fdo::{DBusProxy, RequestNameFlags, RequestNameReply},
    message::Header,
    names::BusName,
    object_server::SignalEmitter,
    proxy::CacheProperties,
};

use self::notification_hint_parsing::{
    hint_progress, hinted_terminal_shell, hinted_window_id, hinted_window_text, parse_actions,
    parse_urgency, reply_prompt,
};
use super::{
    notification_data::{
        CloseReason, DesktopEntryHint, ExpireTimeout, IssuedNotificationIds, NotifAction,
        NotificationBody, NotificationData, NotificationId, NotificationReplacement,
        NotifyingAppName, Outbound, ReplyPrompt, SenderBusBinding, SenderWindowHint, ServerEvent,
    },
    notification_image_policy::image_role,
    spec_hints::{
        HintFlag, hint_flag, hint_str, notification_category, persistence, sound_request,
        spec_app_icon, spec_image,
    },
    vendor_hints::stack_tag,
};
use crate::{
    desktop_notifications::{
        appearance_requests::{AppearanceStatus, AppearanceStatusPublisher},
        notification_data::{FocusedWindowPolicy, Residency, ServedBusEvent},
        quiet_requests::{QuietStatus, QuietStatusPublisher},
        sottomano_bus_objects::{
            BrowserLauncher, BrowserPageReports, ColorSchemeSwitch, NotificationQuietMode,
            PanelMenuHints, TerminalCommandReports, TerminalLauncher, WindowNotifications,
        },
    },
    login_session_presence::sender_login_origin::LoginSessionLookup,
    non_empty_text::non_empty,
    system_protocol_clients::{
        dbus_desktop_buses::{OwnerProcess, serve_object},
        procfs_process_ancestry::process_ancestry,
    },
};

const PATH: &str = "/org/freedesktop/Notifications";
const NAME: &str = "org.freedesktop.Notifications";
const INLINE_REPLY: &str = "inline-reply";
const WINDOW_ID_HINT: &str = "x-window-id";
const NIRI_WINDOW_ID_HINT: &str = "x-niri-window-id";
const TERMINAL_SHELL_PID_HINT: &str = "x-terminal-shell-pid";

struct NotificationServer {
    issued_ids: Arc<IssuedNotificationIds>,
    events: mpsc::Sender<ServerEvent>,
    bus_proxy: Arc<OnceCell<DBusProxy<'static>>>,
    login_sessions: Arc<LoginSessionLookup>,
}

impl NotificationServer {}

#[zbus::interface(name = "org.freedesktop.Notifications")]
#[allow(clippy::unused_async_trait_impl, clippy::unused_self)]
impl NotificationServer {
    #[allow(clippy::too_many_arguments)]
    async fn notify(
        &self,
        app_name: String,
        replaces_id: u32,
        app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: HashMap<String, OwnedVariant>,
        expire_timeout: i32,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> u32 {
        let sender = sender_process(&self.bus_proxy, connection, &header).await;
        let sender_login = self.login_sessions.sender_login_origin(sender).await;
        let id = self
            .issued_ids
            .replaced_or_fresh(NotificationReplacement::from(replaces_id));
        let app_icon = spec_app_icon(&app_icon);
        let image = spec_image(&hints, &app_icon);
        let image_role = image_role(&image).await;
        let (reply_actions, actions): (Vec<NotifAction>, Vec<NotifAction>) =
            parse_actions(&actions)
                .into_iter()
                .partition(|action| action.key == INLINE_REPLY);
        let data = NotificationData {
            app_name: match non_empty(app_name) {
                Some(named) => NotifyingAppName::Named(named),
                None => NotifyingAppName::Unnamed,
            },
            image,
            image_role,
            app_icon,
            summary,
            body: match non_empty(body) {
                Some(text) => NotificationBody::Text(text),
                None => NotificationBody::Bodiless,
            },
            reply: reply_actions
                .first()
                .map_or(ReplyPrompt::NotOffered, |action| {
                    reply_prompt(action, &hints)
                }),
            actions,
            severity: parse_urgency(&hints),
            expire_timeout: ExpireTimeout::client_requested_millis(expire_timeout),
            window_id_hint: match hinted_window_id(&hints) {
                Some(window) => SenderWindowHint::Window(window),
                None => hinted_terminal_shell(&hints),
            },
            compositor_window_text: hinted_window_text(&hints),
            focused_window: FocusedWindowPolicy::Show,
            sender_ancestry: match sender {
                OwnerProcess::Identified(pid) => process_ancestry(pid),
                OwnerProcess::Unidentified => Vec::new(),
            },
            sender,
            sender_login,
            sender_binding: SenderBusBinding::Unbound,
            desktop_entry: match hint_str(&hints, "desktop-entry") {
                Some(entry) => DesktopEntryHint::Entry(entry),
                None => DesktopEntryHint::Unhinted,
            },
            sound_request: sound_request(&hints),
            category: notification_category(&hints),
            residency: match hint_flag(&hints, "resident") {
                HintFlag::Set => Residency::Resident,
                HintFlag::Unset => Residency::Transient,
            },
            persistence: persistence(&hints),
            stack_tag: stack_tag(&hints),
            progress: hint_progress(&hints),
        };
        if let Err(e) = self
            .events
            .send(ServerEvent::Notify {
                id,
                data: Box::new(data),
            })
            .await
        {
            tracing::error!(error = %e, "notifications: dropping Notify");
        }
        u32::from(id)
    }

    async fn close_notification(&self, id: u32) {
        let Ok(id) = NotificationId::try_from(id) else {
            return;
        };
        if let Err(e) = self.events.send(ServerEvent::CloseRequested(id)).await {
            tracing::error!(error = %e, "notifications: dropping CloseNotification");
        }
    }

    fn get_capabilities(&self) -> Vec<String> {
        [
            "body",
            "body-markup",
            "actions",
            "icon-static",
            "persistence",
            "sound",
            INLINE_REPLY,
            "x-sottomano-definition-lists",
        ]
        .iter()
        .map(ToString::to_string)
        .collect()
    }

    fn get_server_information(&self) -> (String, String, String, String) {
        (
            "sottomano".to_owned(),
            "wvhulle".to_owned(),
            env!("CARGO_PKG_VERSION").to_owned(),
            "1.2".to_owned(),
        )
    }

    #[zbus(signal)]
    async fn notification_replied(
        emitter: &SignalEmitter<'_>,
        id: NotificationId,
        text: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn notification_closed(
        emitter: &SignalEmitter<'_>,
        id: NotificationId,
        reason: CloseReason,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn activation_token(
        emitter: &SignalEmitter<'_>,
        id: NotificationId,
        activation_token: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn action_invoked(
        emitter: &SignalEmitter<'_>,
        id: NotificationId,
        action_key: &str,
    ) -> zbus::Result<()>;
}

pub struct ServedNotificationBus<BusEvents> {
    pub events: BusEvents,
    pub signals: NotificationSignals,
}

pub async fn serve(
    connection: Connection,
) -> zbus::Result<ServedNotificationBus<impl Stream<Item = ServedBusEvent> + Send>> {
    let (event_sender, event_receiver) = mpsc::channel(256);
    let (shell_event_sender, shell_event_receiver) = mpsc::channel(256);
    let bus_proxy = Arc::new(OnceCell::new());
    let login_sessions = Arc::new(LoginSessionLookup::default());
    let issued_ids = Arc::new(IssuedNotificationIds::default());
    let window_notifications = WindowNotifications {
        connection: connection.clone(),
        issued_ids: Arc::clone(&issued_ids),
        events: event_sender.clone(),
        bus_proxy: Arc::clone(&bus_proxy),
        login_sessions: Arc::clone(&login_sessions),
    };
    let server = NotificationServer {
        issued_ids,
        events: event_sender,
        bus_proxy: Arc::clone(&bus_proxy),
        login_sessions: Arc::clone(&login_sessions),
    };
    let (quiet_request_sender, quiet_request_receiver) = mpsc::channel(64);
    let quiet_mode = NotificationQuietMode {
        requests: quiet_request_sender,
        bus_proxy: Arc::clone(&bus_proxy),
        login_sessions: Arc::clone(&login_sessions),
        status: QuietStatus::default(),
    };
    let (appearance_request_sender, appearance_request_receiver) = mpsc::channel(64);
    let color_scheme_switch = ColorSchemeSwitch {
        requests: appearance_request_sender,
        bus_proxy: Arc::clone(&bus_proxy),
        login_sessions: Arc::clone(&login_sessions),
        status: AppearanceStatus::default(),
    };
    let command_reports = TerminalCommandReports {
        connection: connection.clone(),
        events: shell_event_sender.clone(),
        bus_proxy: Arc::clone(&bus_proxy),
        login_sessions: Arc::clone(&login_sessions),
    };
    let browser_page_reports = BrowserPageReports {
        connection: connection.clone(),
        events: shell_event_sender.clone(),
        bus_proxy,
        login_sessions,
        browser_windows: BrowserWindowsConfig::default(),
        shell_version: env!("CARGO_PKG_VERSION"),
    };
    let panel_menu_hints = PanelMenuHints {
        events: shell_event_sender.clone(),
    };
    let terminal_launcher = TerminalLauncher {
        events: shell_event_sender.clone(),
    };
    let browser_launcher = BrowserLauncher {
        events: shell_event_sender,
    };
    serve_object(&connection, PATH, server).await?;
    serve_object(&connection, TERMINAL_COMMAND_REPORTS_PATH, command_reports).await?;
    serve_object(&connection, PANEL_MENU_HINTS_PATH, panel_menu_hints).await?;
    serve_object(&connection, TERMINAL_LAUNCHER_PATH, terminal_launcher).await?;
    serve_object(&connection, BROWSER_LAUNCHER_PATH, browser_launcher).await?;
    serve_object(&connection, BROWSER_PAGE_REPORTS_PATH, browser_page_reports).await?;
    serve_object(&connection, WINDOW_NOTIFICATIONS_PATH, window_notifications).await?;
    serve_object(&connection, NOTIFICATION_QUIET_MODE_PATH, quiet_mode).await?;
    serve_object(&connection, COLOR_SCHEME_SWITCH_PATH, color_scheme_switch).await?;

    match connection
        .request_name_with_flags(
            NAME,
            RequestNameFlags::REPLACE_EXISTING | RequestNameFlags::ALLOW_REPLACEMENT,
        )
        .await?
    {
        RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner => {}
        RequestNameReply::InQueue | RequestNameReply::Exists => {
            tracing::error!(%NAME, "notifications: another daemon owns and disallowed replacement; toasts stay dormant until it exits");
        }
    }

    match connection
        .request_name_with_flags(
            BUS_NAME,
            RequestNameFlags::REPLACE_EXISTING | RequestNameFlags::ALLOW_REPLACEMENT,
        )
        .await?
    {
        RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner => {}
        RequestNameReply::InQueue | RequestNameReply::Exists => {
            tracing::error!(
                name = BUS_NAME,
                "another sottomano owns the control bus name and disallowed replacement; queued \
                 to take it over when that one exits"
            );
        }
    }

    let signals = NotificationSignals {
        signal_emitter: SignalEmitter::new(&connection, PATH)?,
    };
    let peers_left = departed_bus_peers(&connection)
        .await?
        .map(ServedBusEvent::PeerLeft);
    let publishers_ready = stream::iter([
        ServedBusEvent::BrowserPageReportsServed,
        ServedBusEvent::QuietStatusPublisherReady(QuietStatusPublisher::new(connection.clone())),
        ServedBusEvent::AppearanceStatusPublisherReady(AppearanceStatusPublisher::new(
            connection.clone(),
        )),
    ]);
    let events = publishers_ready.chain(stream::select(
        stream::select(
            ReceiverStream::new(event_receiver).map(ServedBusEvent::Notification),
            ReceiverStream::new(shell_event_receiver).map(ServedBusEvent::Shell),
        ),
        stream::select(
            stream::select(
                ReceiverStream::new(quiet_request_receiver).map(ServedBusEvent::Quiet),
                ReceiverStream::new(appearance_request_receiver).map(ServedBusEvent::Appearance),
            ),
            peers_left,
        ),
    ));
    Ok(ServedNotificationBus { events, signals })
}

async fn departed_bus_peers(
    connection: &Connection,
) -> zbus::Result<impl Stream<Item = String> + Send + use<>> {
    let bus = DBusProxy::builder(connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    let owner_changes = bus.receive_name_owner_changed().await?;
    Ok(owner_changes.filter_map(|owner_change| {
        let departed = match owner_change.args() {
            Ok(change) => {
                let unique_peer = change.name().starts_with(':');
                let owner_gone = change.new_owner().is_none();
                (unique_peer && owner_gone).then(|| change.name().to_string())
            }
            Err(unreadable_change) => {
                tracing::debug!(%unreadable_change, "notifications: unreadable NameOwnerChanged");
                None
            }
        };
        future::ready(departed)
    }))
}

#[derive(Debug, Clone)]
pub struct NotificationSignals {
    signal_emitter: SignalEmitter<'static>,
}

impl NotificationSignals {
    pub async fn emit_outbound_signal(&self, outbound: Outbound) {
        let signal_emitter = &self.signal_emitter;
        let emitted = match outbound {
            Outbound::ActivationToken { id, token } => {
                NotificationServer::activation_token(signal_emitter, id, &token).await
            }
            Outbound::ActionInvoked { id, key } => {
                NotificationServer::action_invoked(signal_emitter, id, &key).await
            }
            Outbound::Replied { id, text } => {
                NotificationServer::notification_replied(signal_emitter, id, &text).await
            }
            Outbound::Closed { id, reason } => {
                NotificationServer::notification_closed(signal_emitter, id, reason).await
            }
        };
        if let Err(emit_failure) = emitted {
            tracing::warn!(error = %emit_failure, "notifications: emit signal");
        }
    }
}

pub(crate) async fn sender_process(
    bus_proxy: &OnceCell<DBusProxy<'static>>,
    connection: &Connection,
    header: &Header<'_>,
) -> OwnerProcess {
    let Some(sender) = header.sender() else {
        return OwnerProcess::Unidentified;
    };
    let shared_proxy = bus_proxy
        .get_or_try_init(|| {
            DBusProxy::builder(connection)
                .cache_properties(CacheProperties::No)
                .build()
        })
        .await;
    match shared_proxy {
        Ok(shared_bus_proxy) => {
            OwnerProcess::query_bus_owner(shared_bus_proxy, BusName::from(sender.clone())).await
        }
        Err(proxy_failure) => {
            tracing::debug!(error = %proxy_failure, "notifications: bus proxy is unavailable");
            OwnerProcess::Unidentified
        }
    }
}
