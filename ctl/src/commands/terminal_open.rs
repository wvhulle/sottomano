use sottomano_ctl::shell_integration::ShellIntegrationProxy;
use zbus::{Connection, proxy::CacheProperties};

use crate::session_bus_reach::panel_delivery;

pub async fn open_terminal_beside_focus(connection: &Connection) -> zbus::Result<()> {
    let shell_integration = ShellIntegrationProxy::builder(connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    panel_delivery(shell_integration.open_terminal().await)?;
    Ok(())
}
