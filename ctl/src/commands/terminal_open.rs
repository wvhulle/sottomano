use std::process::ExitCode;

use sottomano_ctl::terminal_launcher::TerminalLauncherProxy;
use zbus::{Connection, proxy::CacheProperties};

use crate::session_bus_reach::{PanelDelivery, panel_delivery};

pub async fn open_terminal_beside_focus(connection: &Connection) -> zbus::Result<ExitCode> {
    let terminal_launcher = TerminalLauncherProxy::builder(connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    match panel_delivery(terminal_launcher.open().await)? {
        PanelDelivery::Delivered(()) => Ok(ExitCode::SUCCESS),
        PanelDelivery::PanelAbsent => Ok(ExitCode::FAILURE),
    }
}
