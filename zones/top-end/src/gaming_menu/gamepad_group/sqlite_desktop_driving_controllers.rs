use std::collections::BTreeSet;

use diesel::{ExpressionMethods, QueryDsl, RunQueryDsl, SqliteConnection};
use sottomano_system_readings::sqlite_state_store::{
    StoreError, in_state_store, table_schema::desktop_driving_controllers, with_state_store,
};

pub async fn load() -> BTreeSet<String> {
    with_state_store(
        "gamepad compositor control: load failed",
        read_driving_controllers,
    )
    .await
    .unwrap_or_default()
}

pub async fn save(driving_controllers: BTreeSet<String>) -> Result<(), StoreError> {
    in_state_store(move |connection| write_driving_controllers(connection, &driving_controllers))
        .await
}

fn read_driving_controllers(
    connection: &mut SqliteConnection,
) -> Result<BTreeSet<String>, StoreError> {
    Ok(desktop_driving_controllers::table
        .select(desktop_driving_controllers::controller_key)
        .load::<String>(connection)?
        .into_iter()
        .collect())
}

fn write_driving_controllers(
    connection: &mut SqliteConnection,
    driving_controllers: &BTreeSet<String>,
) -> Result<(), StoreError> {
    let new_controllers: Vec<_> = driving_controllers
        .iter()
        .map(|controller_key| desktop_driving_controllers::controller_key.eq(controller_key))
        .collect();
    connection.immediate_transaction(|connection| {
        diesel::delete(desktop_driving_controllers::table).execute(connection)?;
        diesel::insert_into(desktop_driving_controllers::table)
            .values(new_controllers)
            .execute(connection)?;
        Ok(())
    })
}
