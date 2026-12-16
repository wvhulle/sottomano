use std::process::ExitCode;

use sottomano_ctl::browser_launcher::BrowserLauncherProxy;
use zbus::{Connection, proxy::CacheProperties};

use crate::session_bus_reach::{PanelDelivery, panel_delivery};

pub async fn open_browser_beside_focus(connection: &Connection) -> zbus::Result<ExitCode> {
    let browser_launcher = BrowserLauncherProxy::builder(connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    match panel_delivery(browser_launcher.open().await)? {
        PanelDelivery::Delivered(()) => Ok(ExitCode::SUCCESS),
        PanelDelivery::PanelAbsent => Ok(ExitCode::FAILURE),
    }
}
