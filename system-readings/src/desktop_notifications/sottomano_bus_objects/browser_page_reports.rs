use std::sync::Arc;

use sottomano_app_integration::{
    browser::firefox::firefox_tabs::FirefoxTab, terminal::shell_reports::ShellIntegrationEvent,
};
use sottomano_ctl::{
    browser_page_reports::{BrowserProcessId, BrowserTabId, TabCommand},
    bus_contract::{BROWSER_PAGE_REPORTS_PATH, ControlCallRefusal},
};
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
        self.events
            .send(ShellIntegrationEvent::FirefoxTabsReported {
                browser_pid: BrowserProcessId(browser_pid.cast_signed()),
                tabs,
            })
            .await
            .map_err(|_| ControlCallRefusal::ShellStopped)
    }

    #[zbus(signal)]
    async fn tab_command_requested(
        emitter: &SignalEmitter<'_>,
        browser_pid: BrowserProcessId,
        tab_id: BrowserTabId,
        command: TabCommand,
    ) -> zbus::Result<()>;
}

pub async fn request_browser_tab_command(
    connection: Connection,
    browser_pid: BrowserProcessId,
    tab_id: BrowserTabId,
    command: TabCommand,
) -> zbus::Result<()> {
    let emitter = SignalEmitter::new(&connection, BROWSER_PAGE_REPORTS_PATH)?;
    BrowserPageReports::tab_command_requested(&emitter, browser_pid, tab_id, command).await
}
