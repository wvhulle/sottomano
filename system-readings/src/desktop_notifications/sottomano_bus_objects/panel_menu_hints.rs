use sottomano_app_integration::shell_integration::shell_reports::{
    MenuHintRequest, ShellIntegrationEvent,
};
use sottomano_bus_contract::bus_contract::ControlCallRefusal;
use tokio::sync::mpsc;

pub(crate) struct PanelMenuHints {
    pub(crate) events: mpsc::Sender<ShellIntegrationEvent>,
}

#[zbus::interface(name = "work.sottomano.PanelMenuHints1")]
impl PanelMenuHints {
    async fn show(&self) -> Result<(), ControlCallRefusal> {
        self.events
            .send(ShellIntegrationEvent::MenuHints(MenuHintRequest::Show))
            .await
            .map_err(|_| ControlCallRefusal::ShellStopped)
    }

    async fn hide(&self) -> Result<(), ControlCallRefusal> {
        self.events
            .send(ShellIntegrationEvent::MenuHints(MenuHintRequest::Hide))
            .await
            .map_err(|_| ControlCallRefusal::ShellStopped)
    }
}
