use sottomano_app_integration::shell_integration::shell_reports::ShellIntegrationEvent;
use sottomano_bus_contract::{
    browser_page_reports::NewWindowPage, bus_contract::ControlCallRefusal,
};
use tokio::sync::mpsc;

pub(crate) struct BrowserLauncher {
    pub(crate) events: mpsc::Sender<ShellIntegrationEvent>,
}

impl BrowserLauncher {
    async fn deliver(&self, event: ShellIntegrationEvent) -> Result<(), ControlCallRefusal> {
        self.events
            .send(event)
            .await
            .map_err(|_| ControlCallRefusal::ShellStopped)
    }
}

#[zbus::interface(name = "work.sottomano.BrowserLauncher1")]
impl BrowserLauncher {
    async fn open(&self) -> Result<(), ControlCallRefusal> {
        self.deliver(ShellIntegrationEvent::BrowserRequested(
            NewWindowPage::Blank,
        ))
        .await
    }

    async fn open_address(&self, url: String) -> Result<(), ControlCallRefusal> {
        self.deliver(ShellIntegrationEvent::BrowserRequested(
            NewWindowPage::Address { url },
        ))
        .await
    }

    async fn reopen(&self) -> Result<(), ControlCallRefusal> {
        self.deliver(ShellIntegrationEvent::BrowserReopenRequested)
            .await
    }
}
