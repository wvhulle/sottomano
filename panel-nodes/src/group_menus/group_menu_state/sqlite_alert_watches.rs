use std::collections::BTreeMap;

use diesel::{ExpressionMethods, QueryDsl, RunQueryDsl, SqliteConnection};
use sottomano_surfaces::hover_cards::hover_card_body::hover_card_source_delivery::AlertWatch;
use sottomano_system_readings::sqlite_state_store::{
    StoreError, in_state_store, table_schema::alert_watches, with_state_store,
};

use super::sqlite_panel_pins::StoredNodeKey;
use crate::group_indicators::node_tree::WatchSetting;

pub async fn load() -> BTreeMap<StoredNodeKey, AlertWatch> {
    with_state_store("alert watches: load failed", read_watches)
        .await
        .unwrap_or_default()
}

pub async fn save(target: StoredNodeKey, setting: WatchSetting) -> Result<(), StoreError> {
    in_state_store(move |connection| write_watch(connection, &target, setting)).await
}

fn read_watches(
    connection: &mut SqliteConnection,
) -> Result<BTreeMap<StoredNodeKey, AlertWatch>, StoreError> {
    Ok(alert_watches::table
        .select((
            (
                alert_watches::group_family,
                alert_watches::group_instance,
                alert_watches::indicator_name,
            ),
            alert_watches::watching,
        ))
        .load::<(StoredNodeKey, AlertWatch)>(connection)?
        .into_iter()
        .collect())
}

fn write_watch(
    connection: &mut SqliteConnection,
    target: &StoredNodeKey,
    setting: WatchSetting,
) -> Result<(), StoreError> {
    match setting {
        WatchSetting::Set(watch) => diesel::replace_into(alert_watches::table)
            .values((
                alert_watches::group_family.eq(target.group_family),
                alert_watches::group_instance.eq(&target.group_instance),
                alert_watches::indicator_name.eq(&target.indicator_name),
                alert_watches::watching.eq(watch),
            ))
            .execute(connection)?,
        WatchSetting::Unset => diesel::delete(alert_watches::table)
            .filter(alert_watches::group_family.eq(target.group_family))
            .filter(alert_watches::group_instance.eq(&target.group_instance))
            .filter(alert_watches::indicator_name.eq(&target.indicator_name))
            .execute(connection)?,
    };
    Ok(())
}
