use std::process::ExitCode;

use sottomano_bus_contract::{
    browser_launcher::BrowserLauncher1Proxy,
    browser_page_reports::NewWindowPage,
    bus_contract::ControlCallRefusal,
    session_bus_reach::{PanelDelivery, panel_delivery},
};
use zbus::{Connection, proxy::CacheProperties};

pub async fn open_browser_beside_focus(
    connection: &Connection,
    page: NewWindowPage,
) -> Result<ExitCode, ControlCallRefusal> {
    let browser_launcher = BrowserLauncher1Proxy::builder(connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    let opened = match page {
        NewWindowPage::Blank => browser_launcher.open().await,
        NewWindowPage::Address { url } => browser_launcher.open_address(&url).await,
    };
    match panel_delivery(opened)? {
        PanelDelivery::Delivered(()) => Ok(ExitCode::SUCCESS),
        PanelDelivery::PanelAbsent => Ok(ExitCode::FAILURE),
    }
}

pub async fn reopen_browser_window(
    connection: &Connection,
) -> Result<ExitCode, ControlCallRefusal> {
    let browser_launcher = BrowserLauncher1Proxy::builder(connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    match panel_delivery(browser_launcher.reopen().await)? {
        PanelDelivery::Delivered(()) => Ok(ExitCode::SUCCESS),
        PanelDelivery::PanelAbsent => Ok(ExitCode::FAILURE),
    }
}
