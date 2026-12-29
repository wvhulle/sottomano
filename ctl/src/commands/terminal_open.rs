use std::process::ExitCode;

use sottomano_bus_contract::{
    bus_contract::ControlCallRefusal,
    session_bus_reach::{PanelDelivery, panel_delivery},
    terminal_launcher::TerminalLauncher1Proxy,
};
use zbus::{Connection, proxy::CacheProperties};

pub async fn open_terminal_beside_focus(
    connection: &Connection,
) -> Result<ExitCode, ControlCallRefusal> {
    let terminal_launcher = TerminalLauncher1Proxy::builder(connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    match panel_delivery(terminal_launcher.open().await)? {
        PanelDelivery::Delivered(()) => Ok(ExitCode::SUCCESS),
        PanelDelivery::PanelAbsent => Ok(ExitCode::FAILURE),
    }
}
