use std::collections::HashMap;

use diesel::{ExpressionMethods, Insertable, QueryDsl, Queryable, RunQueryDsl, SqliteConnection};
use nalgebra::{Matrix3, Vector3};
use sottomano_db_migrations::table_schema::battery_power_models;

use crate::{
    battery_power_profiles::{
        battery_time_forecast::RegressionState, power_profiles_daemon::Profile,
    },
    sqlite_state_store::{StoreError, with_state_store},
};

#[derive(Queryable, Insertable)]
#[diesel(table_name = battery_power_models)]
struct StoredPowerModel {
    battery_serial: String,
    power_profile: String,
    base_watts: f64,
    brightness_watts: f64,
    load_watts: f64,
    covariance_base_base: f64,
    covariance_base_brightness: f64,
    covariance_base_load: f64,
    covariance_brightness_brightness: f64,
    covariance_brightness_load: f64,
    covariance_load_load: f64,
}

impl StoredPowerModel {
    fn new(battery: &str, profile: Profile, state: RegressionState) -> Self {
        Self {
            battery_serial: battery.to_owned(),
            power_profile: profile.name().to_owned(),
            base_watts: state.coefficients[0],
            brightness_watts: state.coefficients[1],
            load_watts: state.coefficients[2],
            covariance_base_base: state.covariance[(0, 0)],
            covariance_base_brightness: state.covariance[(0, 1)],
            covariance_base_load: state.covariance[(0, 2)],
            covariance_brightness_brightness: state.covariance[(1, 1)],
            covariance_brightness_load: state.covariance[(1, 2)],
            covariance_load_load: state.covariance[(2, 2)],
        }
    }
}

impl From<StoredPowerModel> for RegressionState {
    fn from(stored: StoredPowerModel) -> Self {
        Self {
            coefficients: Vector3::new(
                stored.base_watts,
                stored.brightness_watts,
                stored.load_watts,
            ),
            covariance: Matrix3::new(
                stored.covariance_base_base,
                stored.covariance_base_brightness,
                stored.covariance_base_load,
                stored.covariance_base_brightness,
                stored.covariance_brightness_brightness,
                stored.covariance_brightness_load,
                stored.covariance_base_load,
                stored.covariance_brightness_load,
                stored.covariance_load_load,
            ),
        }
    }
}

pub async fn load_power_regressions(battery: String) -> HashMap<Profile, RegressionState> {
    with_state_store("power regression: load failed", move |connection| {
        read_models(connection, &battery)
    })
    .await
    .unwrap_or_default()
}

pub async fn save_power_regression(battery: String, profile: Profile, state: RegressionState) {
    with_state_store("power regression: save failed", move |connection| {
        write_model(connection, &battery, profile, state)
    })
    .await;
}

fn read_models(
    connection: &mut SqliteConnection,
    battery: &str,
) -> Result<HashMap<Profile, RegressionState>, StoreError> {
    Ok(battery_power_models::table
        .filter(battery_power_models::battery_serial.eq(battery))
        .load::<StoredPowerModel>(connection)?
        .into_iter()
        .filter_map(|stored| {
            let profile = Profile::ALL
                .into_iter()
                .find(|profile| profile.name() == stored.power_profile)?;
            Some((profile, RegressionState::from(stored)))
        })
        .collect())
}

fn write_model(
    connection: &mut SqliteConnection,
    battery: &str,
    profile: Profile,
    state: RegressionState,
) -> Result<(), StoreError> {
    diesel::replace_into(battery_power_models::table)
        .values(StoredPowerModel::new(battery, profile, state))
        .execute(connection)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use nalgebra::{Matrix3, Vector3};

    use super::{Profile, RegressionState, read_models, write_model};
    use crate::sqlite_state_store::migrated_in_memory_store;

    fn distinct_state() -> RegressionState {
        RegressionState {
            coefficients: Vector3::new(1.5, 2.5, 3.5),
            covariance: Matrix3::new(11.0, 12.0, 13.0, 12.0, 22.0, 23.0, 13.0, 23.0, 33.0),
        }
    }

    #[test]
    fn coefficients_and_covariance_survive_a_round_trip() {
        let mut connection = migrated_in_memory_store();
        write_model(&mut connection, "BAT0", Profile::Balanced, distinct_state()).unwrap();

        let models = read_models(&mut connection, "BAT0").unwrap();
        assert_eq!(models[&Profile::Balanced], distinct_state());
    }
}
