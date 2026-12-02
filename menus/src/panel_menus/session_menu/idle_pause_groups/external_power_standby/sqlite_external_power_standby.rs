use sottomano_system_readings::sqlite_state_store::{
    StoreError, flag_set_when, in_state_store, singleton_row, upsert_column, with_state_store,
};

use super::ExternalPowerStandby;

const STANDBY_TABLE: &str = "standby_on_external_power";
const PERMITTED_COLUMN: &str = "permitted";

pub async fn load() -> ExternalPowerStandby {
    with_state_store(
        "standby on external power: load failed",
        read_external_power_standby,
    )
    .await
    .unwrap_or(ExternalPowerStandby::Skipped)
}

pub async fn save(external_power_standby: ExternalPowerStandby) -> Result<(), StoreError> {
    in_state_store(async |connection| {
        write_external_power_standby(connection, external_power_standby).await
    })
    .await
}

async fn read_external_power_standby(
    connection: &turso::Connection,
) -> Result<ExternalPowerStandby, StoreError> {
    let stored = singleton_row(
        connection,
        "SELECT permitted FROM standby_on_external_power WHERE id = 0",
        |columns, row| {
            Ok(match columns.integer(row, PERMITTED_COLUMN)? {
                0 => ExternalPowerStandby::Skipped,
                _ => ExternalPowerStandby::Permitted,
            })
        },
    )
    .await?;
    Ok(stored.unwrap_or(ExternalPowerStandby::Skipped))
}

async fn write_external_power_standby(
    connection: &turso::Connection,
    external_power_standby: ExternalPowerStandby,
) -> Result<(), StoreError> {
    upsert_column(
        connection,
        STANDBY_TABLE,
        PERMITTED_COLUMN,
        flag_set_when(external_power_standby, ExternalPowerStandby::Permitted),
    )
    .await
}

#[cfg(test)]
mod tests {
    use sottomano_system_readings::sqlite_state_store::migrated_in_memory_store;

    use super::{ExternalPowerStandby, read_external_power_standby, write_external_power_standby};

    #[tokio::test]
    async fn a_fresh_store_skips_standby_on_external_power() {
        let connection = migrated_in_memory_store().await;

        assert_eq!(
            read_external_power_standby(&connection).await.unwrap(),
            ExternalPowerStandby::Skipped
        );
    }

    #[tokio::test]
    async fn each_choice_survives_a_round_trip() {
        let connection = migrated_in_memory_store().await;
        for choice in [
            ExternalPowerStandby::Permitted,
            ExternalPowerStandby::Skipped,
        ] {
            write_external_power_standby(&connection, choice)
                .await
                .unwrap();

            assert_eq!(
                read_external_power_standby(&connection).await.unwrap(),
                choice
            );
        }
    }
}
