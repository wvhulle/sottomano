use sottomano_app_integration::shell_integration::shell_reports::ShellIntegrationEvent;
use sottomano_bus_contract::bus_contract::ControlCallRefusal;
use tokio::sync::mpsc;

pub(crate) struct TerminalLauncher {
    pub(crate) events: mpsc::Sender<ShellIntegrationEvent>,
}

#[zbus::interface(name = "work.sottomano.TerminalLauncher1")]
impl TerminalLauncher {
    async fn open(&self) -> Result<(), ControlCallRefusal> {
        self.events
            .send(ShellIntegrationEvent::TerminalRequested)
            .await
            .map_err(|_| ControlCallRefusal::ShellStopped)
    }
}
