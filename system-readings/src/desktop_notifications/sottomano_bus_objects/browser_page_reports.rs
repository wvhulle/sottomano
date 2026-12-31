use std::sync::Arc;

use sottomano_app_integration::{
    browser::firefox::firefox_tabs::FirefoxTab,
    shell_integration::shell_reports::ShellIntegrationEvent,
};
use sottomano_bus_contract::{
    browser_page_reports::{BrowserTabId, HostFrame, NewTabPlacement, TabCommand},
    bus_contract::{BROWSER_PAGE_REPORTS_PATH, ControlCallRefusal},
};
use sottomano_system_ids::ProcessId;
use sottomano_toml_config::browser_windows::BrowserWindowsConfig;
use tokio::sync::{OnceCell, mpsc};
use zbus::{Connection, fdo::DBusProxy, message::Header, object_server::SignalEmitter};

use crate::{
    desktop_notifications::freedesktop_notification_server::sender_process,
    login_session_presence::sender_login_origin::{LoginSessionLookup, SenderLoginOrigin},
    system_protocol_clients::{
        dbus_desktop_buses::OwnerProcess, procfs_process_ancestry::process_ancestry,
    },
};

pub(crate) struct BrowserPageReports {
    pub(crate) connection: Connection,
    pub(crate) events: mpsc::Sender<ShellIntegrationEvent>,
    pub(crate) bus_proxy: Arc<OnceCell<DBusProxy<'static>>>,
    pub(crate) login_sessions: Arc<LoginSessionLookup>,
    pub(crate) browser_windows: BrowserWindowsConfig,
    pub(crate) shell_version: &'static str,
}

#[zbus::interface(name = "work.sottomano.BrowserPageReports1")]
impl BrowserPageReports {
    async fn report_open_tabs(
        &self,
        tabs_json: String,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<(), ControlCallRefusal> {
        let tabs: Vec<FirefoxTab> = serde_json::from_str(&tabs_json).map_err(|error| {
            tracing::warn!(error = %error, "firefox: undecodable tab report");
            ControlCallRefusal::TabsUndecodable
        })?;
        let reporter = sender_process(&self.bus_proxy, &self.connection, &header).await;
        if self.login_sessions.sender_login_origin(reporter).await == SenderLoginOrigin::RemoteLogin
        {
            return Ok(());
        }
        let OwnerProcess::Identified(reporter_pid) = reporter else {
            return Err(ControlCallRefusal::CallerProcessUnknown);
        };
        let Some(&browser_pid) = process_ancestry(reporter_pid).get(1) else {
            return Err(ControlCallRefusal::CallerHasNoParentBrowser);
        };
        let Some(reporter_bus_name) = header.sender() else {
            return Err(ControlCallRefusal::CallerHasNoBusName);
        };
        tracing::debug!(
            %browser_pid,
            reporter = %reporter_bus_name,
            tab_count = tabs.len(),
            "firefox tabs reported"
        );
        self.events
            .send(ShellIntegrationEvent::FirefoxTabsReported {
                browser_pid,
                reporter_bus_name: reporter_bus_name.to_string(),
                tabs,
            })
            .await
            .map_err(|_| ControlCallRefusal::ShellStopped)
    }

    #[zbus(signal)]
    async fn tab_command_requested(
        emitter: &SignalEmitter<'_>,
        browser_pid: ProcessId,
        tab_id: BrowserTabId,
        command: TabCommand,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn host_frame_requested(
        emitter: &SignalEmitter<'_>,
        browser_pid: ProcessId,
        frame_json: String,
    ) -> zbus::Result<()>;

    #[zbus(property)]
    fn new_tab_placement(&self) -> NewTabPlacement {
        let placement = self.browser_windows.new_tab_placement;
        tracing::info!(?placement, "firefox read the new tab placement");
        placement
    }

    #[zbus(property)]
    fn shell_version(&self) -> &'static str {
        tracing::debug!(
            version = self.shell_version,
            "firefox read the shell version"
        );
        self.shell_version
    }
}

pub async fn request_browser_host_frame(
    connection: Connection,
    browser_pid: ProcessId,
    frame: HostFrame,
) -> zbus::Result<()> {
    let frame_json = serde_json::to_string(&frame)
        .map_err(|encoding_failure| zbus::Error::Failure(encoding_failure.to_string()))?;
    tracing::debug!(%browser_pid, "firefox host frame requested");
    let emitter = SignalEmitter::new(&connection, BROWSER_PAGE_REPORTS_PATH)?;
    BrowserPageReports::host_frame_requested(&emitter, browser_pid, frame_json).await
}

pub async fn publish_browser_windows(
    connection: Connection,
    browser_windows: BrowserWindowsConfig,
) -> zbus::Result<()> {
    let reports_object = connection
        .object_server()
        .interface::<_, BrowserPageReports>(BROWSER_PAGE_REPORTS_PATH)
        .await?;
    let mut published = reports_object.get_mut().await;
    if published.browser_windows == browser_windows {
        return Ok(());
    }
    tracing::info!(
        placement = ?browser_windows.new_tab_placement,
        "new tab placement changed"
    );
    published.browser_windows = browser_windows;
    published
        .new_tab_placement_changed(reports_object.signal_emitter())
        .await
}

pub async fn request_browser_tab_command(
    connection: Connection,
    browser_pid: ProcessId,
    tab_id: BrowserTabId,
    command: TabCommand,
) -> zbus::Result<()> {
    tracing::debug!(%browser_pid, ?tab_id, ?command, "firefox tab command requested");
    let emitter = SignalEmitter::new(&connection, BROWSER_PAGE_REPORTS_PATH)?;
    BrowserPageReports::tab_command_requested(&emitter, browser_pid, tab_id, command).await
}
