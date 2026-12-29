use clap::Args;
use sottomano_bus_contract::{
    bus_contract::ControlCallRefusal, session_bus_reach::panel_delivery,
    window_notifications::WindowNotifications1Proxy,
};
use zbus::{Connection, proxy::CacheProperties};

#[derive(Debug, Args)]
pub struct CloseArguments {
    #[arg(
        long,
        help = "Program whose toasts to close, as passed to notify --program."
    )]
    program: String,
    #[arg(
        long,
        help = "Tag the toasts were sent with, as passed to notify --tag."
    )]
    tag: String,
}

impl CloseArguments {
    pub async fn send(self, connection: &Connection) -> Result<(), ControlCallRefusal> {
        let notifier = WindowNotifications1Proxy::builder(connection)
            .cache_properties(CacheProperties::No)
            .build()
            .await?;
        panel_delivery(notifier.close_tagged(&self.program, &self.tag).await)?;
        Ok(())
    }
}
