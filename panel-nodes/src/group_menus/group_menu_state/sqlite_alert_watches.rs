use std::collections::HashMap;

use diesel::{ExpressionMethods, QueryDsl, RunQueryDsl, SqliteConnection};
use sottomano_surfaces::{
    hover_cards::hover_card_body::shown_hover_card::AlertWatch,
    menu_handles::menu_pins::GroupMenuPin,
};
use sottomano_system_readings::sqlite_state_store::{
    StoreError, in_state_store, table_schema::alert_watches, with_state_store,
};

use crate::group_indicators::node_tree::WatchSetting;

pub async fn load() -> HashMap<GroupMenuPin, AlertWatch> {
    with_state_store("alert watches: load failed", read_watches)
        .await
        .unwrap_or_default()
}

pub async fn save(node: GroupMenuPin, setting: WatchSetting) -> Result<(), StoreError> {
    in_state_store(move |connection| write_watch(connection, &node, setting)).await
}

fn read_watches(
    connection: &mut SqliteConnection,
) -> Result<HashMap<GroupMenuPin, AlertWatch>, StoreError> {
    let stored_watches: Vec<(String, AlertWatch)> = alert_watches::table
        .select((alert_watches::node_path, alert_watches::watching))
        .load(connection)?;
    Ok(stored_watches
        .into_iter()
        .filter_map(|(node_path, watch)| {
            let node = serde_json::from_str(&node_path)
                .inspect_err(|error| {
                    tracing::warn!(node_path, error = %error, "stored bell addresses no node");
                })
                .ok()?;
            Some((node, watch))
        })
        .collect())
}

fn write_watch(
    connection: &mut SqliteConnection,
    node: &GroupMenuPin,
    setting: WatchSetting,
) -> Result<(), StoreError> {
    let node_path = serde_json::to_string(&node.remembered())?;
    match setting {
        WatchSetting::Set(watch) => diesel::replace_into(alert_watches::table)
            .values((
                alert_watches::node_path.eq(node_path),
                alert_watches::watching.eq(watch),
            ))
            .execute(connection)?,
        WatchSetting::Unset => diesel::delete(alert_watches::table)
            .filter(alert_watches::node_path.eq(node_path))
            .execute(connection)?,
    };
    Ok(())
}
