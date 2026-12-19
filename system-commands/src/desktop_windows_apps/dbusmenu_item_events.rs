use std::time::{SystemTime, UNIX_EPOCH};

use sottomano_system_readings::desktop_windows_apps::{
    application_menu_nodes::DbusMenuItemId,
    dbusmenu_menu_bar_layout::{DbusMenuLocation, dbusmenu_proxy},
};
use zbus::Variant;

use crate::sink_write_errors::BusWriteError;

const CLICKED_EVENT: &str = "clicked";
const OPENED_EVENT: &str = "opened";

fn event_timestamp() -> u32 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(since_epoch) => u32::try_from(since_epoch.as_secs())
            .expect("dbusmenu event timestamps are u32 seconds, which last until 2106"),
        Err(before_epoch) => {
            tracing::warn!(%before_epoch, "dbusmenu: the wall clock is before 1970");
            0
        }
    }
}

async fn send_menu_event(
    connection: &zbus::Connection,
    location: &DbusMenuLocation,
    item_id: DbusMenuItemId,
    event_id: &str,
) -> zbus::Result<()> {
    dbusmenu_proxy(connection, location)
        .await?
        .event(item_id, event_id, &Variant::I32(0), event_timestamp())
        .await
}

pub async fn click_dbusmenu_item(
    connection: zbus::Connection,
    location: DbusMenuLocation,
    item_id: DbusMenuItemId,
) -> Result<(), BusWriteError> {
    Ok(send_menu_event(&connection, &location, item_id, CLICKED_EVENT).await?)
}

pub async fn open_dbusmenu_submenu(
    connection: zbus::Connection,
    location: DbusMenuLocation,
    item_id: DbusMenuItemId,
) {
    let opened = async {
        let menu_proxy = dbusmenu_proxy(&connection, &location).await?;
        menu_proxy.about_to_show(item_id).await?;
        send_menu_event(&connection, &location, item_id, OPENED_EVENT).await
    };
    if let Err(open_failure) = opened.await {
        tracing::debug!(%item_id, error = %open_failure, "window menu bar: open submenu");
    }
}

pub async fn prepare_dbusmenu_submenus(
    connection: zbus::Connection,
    location: DbusMenuLocation,
    submenu_ids: Vec<DbusMenuItemId>,
) {
    let menu_proxy = match dbusmenu_proxy(&connection, &location).await {
        Ok(menu_proxy) => menu_proxy,
        Err(proxy_failure) => {
            tracing::debug!(error = %proxy_failure, "window menu bar: prepare submenus");
            return;
        }
    };
    for submenu_id in submenu_ids {
        if let Err(prepare_failure) = menu_proxy.about_to_show(submenu_id).await {
            tracing::debug!(%submenu_id, error = %prepare_failure, "window menu bar: prepare submenu");
        }
    }
}
