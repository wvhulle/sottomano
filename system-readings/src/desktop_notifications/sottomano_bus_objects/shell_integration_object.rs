use std::sync::Arc;

use sottomano_app_integration::terminal::shell_reports::{
    ShellActivity, ShellIntegrationEvent, ShellReport,
};
use sottomano_ctl::shell_integration::{FinishedCommand, ShellPlace};
use tokio::sync::{OnceCell, mpsc};
use zbus::{Connection, fdo, fdo::DBusProxy, message::Header};

use crate::{
    desktop_notifications::freedesktop_notification_server::sender_process,
    system_protocol_clients::{
        dbus_desktop_buses::OwnerProcess, procfs_process_ancestry::process_ancestry,
    },
};

pub(crate) struct ShellIntegrationObject {
    pub(crate) events: mpsc::Sender<ShellIntegrationEvent>,
    pub(crate) bus_proxy: Arc<OnceCell<DBusProxy<'static>>>,
}

impl ShellIntegrationObject {
    async fn reporting_shell_pid(
        &self,
        connection: &Connection,
        header: &Header<'_>,
    ) -> fdo::Result<i32> {
        let OwnerProcess::Identified(reporter_pid) =
            sender_process(&self.bus_proxy, connection, header).await
        else {
            return Err(fdo::Error::AccessDenied(
                "the reporting process is unknown to the bus".to_owned(),
            ));
        };
        let Some(&shell_pid) = process_ancestry(reporter_pid).get(1) else {
            return Err(fdo::Error::AccessDenied(
                "the reporting process has no parent shell".to_owned(),
            ));
        };
        Ok(shell_pid.cast_signed())
    }

    async fn deliver(&self, event: ShellIntegrationEvent) -> fdo::Result<()> {
        self.events
            .send(event)
            .await
            .map_err(|closed| fdo::Error::Failed(closed.to_string()))
    }
}

#[zbus::interface(name = "work.sottomano.Shell1")]
impl ShellIntegrationObject {
    async fn report_prompt(
        &self,
        place: ShellPlace,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> fdo::Result<()> {
        let shell_pid = self.reporting_shell_pid(connection, &header).await?;
        self.deliver(ShellIntegrationEvent::Reported {
            shell_pid,
            report: ShellReport::new(place, ShellActivity::AtPrompt),
        })
        .await
    }

    async fn report_command_started(
        &self,
        place: ShellPlace,
        command_line: String,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> fdo::Result<()> {
        let shell_pid = self.reporting_shell_pid(connection, &header).await?;
        self.deliver(ShellIntegrationEvent::Reported {
            shell_pid,
            report: ShellReport::new(place, ShellActivity::Running { command_line }),
        })
        .await
    }

    async fn report_command_finished(
        &self,
        place: ShellPlace,
        finished: FinishedCommand,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> fdo::Result<()> {
        let shell_pid = self.reporting_shell_pid(connection, &header).await?;
        self.deliver(ShellIntegrationEvent::CommandFinished {
            shell_pid,
            report: ShellReport::new(place, ShellActivity::AtPrompt),
            finished,
        })
        .await
    }

    async fn open_terminal(&self) -> fdo::Result<()> {
        self.deliver(ShellIntegrationEvent::TerminalRequested).await
    }
}
