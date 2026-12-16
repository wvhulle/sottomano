use std::process::ExitCode;

use sottomano_ctl::shell_integration::ShellIntegrationProxy;
use zbus::{Connection, proxy::CacheProperties};

use crate::session_bus_reach::{PanelDelivery, panel_delivery};

pub async fn open_terminal_beside_focus(connection: &Connection) -> zbus::Result<ExitCode> {
    let shell_integration = ShellIntegrationProxy::builder(connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    match panel_delivery(shell_integration.open_terminal().await)? {
        PanelDelivery::Delivered(()) => Ok(ExitCode::SUCCESS),
        PanelDelivery::PanelAbsent => Ok(ExitCode::FAILURE),
    }
}
