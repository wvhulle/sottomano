use std::{sync::Arc, time::Duration};

use sottomano_app_integration::shell_integration::shell_reports::{
    ShellActivity, ShellIntegrationEvent, ShellReport,
};
use sottomano_bus_contract::{
    bus_contract::ControlCallRefusal,
    terminal_command_reports::{FinishedCommand, ShellPlace},
};
use sottomano_system_ids::ProcessId;
use tokio::sync::{OnceCell, mpsc};
use zbus::{Connection, fdo::DBusProxy, message::Header};

use crate::{
    desktop_notifications::freedesktop_notification_server::sender_process,
    login_session_presence::sender_login_origin::{LoginSessionLookup, SenderLoginOrigin},
    system_protocol_clients::{
        dbus_desktop_buses::OwnerProcess, procfs_process_ancestry::process_ancestry,
    },
};

pub(crate) struct TerminalCommandReports {
    pub(crate) connection: Connection,
    pub(crate) events: mpsc::Sender<ShellIntegrationEvent>,
    pub(crate) bus_proxy: Arc<OnceCell<DBusProxy<'static>>>,
    pub(crate) login_sessions: Arc<LoginSessionLookup>,
}

impl TerminalCommandReports {
    async fn deliver_from_local_shell(
        &self,
        header: &Header<'_>,
        event_for_shell: impl FnOnce(ProcessId) -> ShellIntegrationEvent,
    ) -> Result<(), ControlCallRefusal> {
        let reporter = sender_process(&self.bus_proxy, &self.connection, header).await;
        if self.login_sessions.sender_login_origin(reporter).await == SenderLoginOrigin::RemoteLogin
        {
            return Ok(());
        }
        let OwnerProcess::Identified(reporter_pid) = reporter else {
            return Err(ControlCallRefusal::CallerProcessUnknown);
        };
        let Some(&shell_pid) = process_ancestry(reporter_pid).get(1) else {
            return Err(ControlCallRefusal::CallerHasNoParentShell);
        };
        self.events
            .send(event_for_shell(shell_pid))
            .await
            .map_err(|_| ControlCallRefusal::ShellStopped)
    }
}

#[zbus::interface(name = "work.sottomano.TerminalCommandReports1")]
impl TerminalCommandReports {
    async fn report_prompt(
        &self,
        shell: String,
        cwd: String,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<(), ControlCallRefusal> {
        let place = ShellPlace { shell, cwd };
        self.deliver_from_local_shell(&header, |shell_pid| ShellIntegrationEvent::Reported {
            shell_pid,
            report: ShellReport::new(place, ShellActivity::AtPrompt),
        })
        .await
    }

    async fn report_command_started(
        &self,
        shell: String,
        cwd: String,
        command_line: String,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<(), ControlCallRefusal> {
        let place = ShellPlace { shell, cwd };
        self.deliver_from_local_shell(&header, |shell_pid| ShellIntegrationEvent::Reported {
            shell_pid,
            report: ShellReport::new(place, ShellActivity::Running { command_line }),
        })
        .await
    }

    async fn report_command_finished(
        &self,
        shell: String,
        cwd: String,
        command_line: String,
        exit_code: i32,
        duration: Duration,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<(), ControlCallRefusal> {
        let place = ShellPlace { shell, cwd };
        let finished = FinishedCommand {
            command_line,
            exit_code,
            duration,
        };
        self.deliver_from_local_shell(&header, |shell_pid| {
            ShellIntegrationEvent::CommandFinished {
                shell_pid,
                report: ShellReport::new(place, ShellActivity::AtPrompt),
                finished,
            }
        })
        .await
    }
}
