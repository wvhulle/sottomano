use std::collections::BTreeMap;

use diesel::{ExpressionMethods, Insertable, Queryable, RunQueryDsl, SqliteConnection};
use sottomano_surfaces::hover_cards::hover_card_body::hover_card_source_delivery::AlertWatch;
use sottomano_system_readings::sqlite_state_store::{
    StoreError, in_state_store, table_schema::alert_watches, with_state_store,
};

use super::sqlite_panel_pins::{PanelPinRow, StoredGroupMenuPin};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchChange {
    Set(AlertWatch),
    Cleared,
}

#[derive(Queryable, Insertable)]
#[diesel(table_name = alert_watches)]
struct AlertWatchRow {
    group_family: String,
    group_instance: String,
    indicator_name: String,
    watching: String,
}

const WATCHED: &str = "watched";
const UNWATCHED: &str = "unwatched";

fn stored_watch(watch: AlertWatch) -> &'static str {
    match watch {
        AlertWatch::Watched => WATCHED,
        AlertWatch::Unwatched => UNWATCHED,
    }
}

pub async fn load() -> BTreeMap<StoredGroupMenuPin, AlertWatch> {
    with_state_store("alert watches: load failed", read_watches)
        .await
        .unwrap_or_default()
}

pub async fn save(target: StoredGroupMenuPin, change: WatchChange) -> Result<(), StoreError> {
    in_state_store(move |connection| write_watch(connection, &target, change)).await
}

fn read_watches(
    connection: &mut SqliteConnection,
) -> Result<BTreeMap<StoredGroupMenuPin, AlertWatch>, StoreError> {
    Ok(alert_watches::table
        .load::<AlertWatchRow>(connection)?
        .into_iter()
        .map(|row| {
            let watch = match row.watching.as_str() {
                WATCHED => AlertWatch::Watched,
                _ => AlertWatch::Unwatched,
            };
            let target = StoredGroupMenuPin::from(PanelPinRow {
                group_family: row.group_family,
                group_instance: row.group_instance,
                indicator_name: row.indicator_name,
            });
            (target, watch)
        })
        .collect())
}

fn write_watch(
    connection: &mut SqliteConnection,
    target: &StoredGroupMenuPin,
    change: WatchChange,
) -> Result<(), StoreError> {
    let key = PanelPinRow::from(target);
    diesel::delete(alert_watches::table)
        .filter(alert_watches::group_family.eq(&key.group_family))
        .filter(alert_watches::group_instance.eq(&key.group_instance))
        .filter(alert_watches::indicator_name.eq(&key.indicator_name))
        .execute(connection)?;
    if let WatchChange::Set(watch) = change {
        diesel::insert_into(alert_watches::table)
            .values(AlertWatchRow {
                group_family: key.group_family,
                group_instance: key.group_instance,
                indicator_name: key.indicator_name,
                watching: stored_watch(watch).to_owned(),
            })
            .execute(connection)?;
    }
    Ok(())
}
