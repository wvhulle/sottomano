use std::process::ExitCode;

use sottomano_bus_contract::{
    browser_launcher::BrowserLauncher1Proxy,
    bus_contract::ControlCallRefusal,
    session_bus_reach::{PanelDelivery, panel_delivery},
};
use zbus::{Connection, proxy::CacheProperties};

pub async fn open_browser_beside_focus(
    connection: &Connection,
) -> Result<ExitCode, ControlCallRefusal> {
    let browser_launcher = BrowserLauncher1Proxy::builder(connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    match panel_delivery(browser_launcher.open().await)? {
        PanelDelivery::Delivered(()) => Ok(ExitCode::SUCCESS),
        PanelDelivery::PanelAbsent => Ok(ExitCode::FAILURE),
    }
}
