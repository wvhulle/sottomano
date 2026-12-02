use diesel::{ExpressionMethods, Insertable, QueryDsl, Queryable, RunQueryDsl, SqliteConnection};
use sottomano_db_migrations::table_schema::battery_charge_bins;
use sottomano_system_readings::{
    battery_power_profiles::battery_time_forecast::{CHARGE_BINS, ChargeCurve, PowerBin},
    sqlite_state_store::{StoreError, with_state_store},
};

#[derive(Queryable, Insertable)]
#[diesel(table_name = battery_charge_bins)]
struct StoredChargeBin {
    battery_serial: String,
    charge_bin: i64,
    mean_watts: f64,
    watts_variance: f64,
}

pub async fn load(battery: String) -> Box<ChargeCurve> {
    Box::new(
        with_state_store("charge curve: load failed", move |connection| {
            read_curve(connection, &battery)
        })
        .await
        .unwrap_or_default(),
    )
}

pub async fn save(battery: String, bin: usize, curve: ChargeCurve) {
    with_state_store("charge curve: save failed", move |connection| {
        write_bin(connection, &battery, bin, &curve)
    })
    .await;
}

fn read_curve(connection: &mut SqliteConnection, battery: &str) -> Result<ChargeCurve, StoreError> {
    Ok(battery_charge_bins::table
        .filter(battery_charge_bins::battery_serial.eq(battery))
        .load::<StoredChargeBin>(connection)?
        .into_iter()
        .fold(ChargeCurve::default(), |mut curve, stored| {
            match usize::try_from(stored.charge_bin) {
                Ok(bin) if bin < CHARGE_BINS => {
                    curve.bins[bin] = Some(PowerBin {
                        mean_w: stored.mean_watts,
                        variance: stored.watts_variance,
                    });
                }
                _ => tracing::warn!(
                    bin = stored.charge_bin,
                    battery,
                    "charge curve: skipping an out-of-range bin"
                ),
            }
            curve
        }))
}

fn write_bin(
    connection: &mut SqliteConnection,
    battery: &str,
    bin: usize,
    curve: &ChargeCurve,
) -> Result<(), StoreError> {
    if let Some(power) = curve.bins.get(bin).copied().flatten() {
        diesel::replace_into(battery_charge_bins::table)
            .values(StoredChargeBin {
                battery_serial: battery.to_owned(),
                charge_bin: i64::try_from(bin)?,
                mean_watts: power.mean_w,
                watts_variance: power.variance,
            })
            .execute(connection)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use sottomano_system_readings::sqlite_state_store::migrated_in_memory_store;

    use super::*;

    #[test]
    fn bins_survive_a_round_trip() {
        let mut connection = migrated_in_memory_store();
        let mut curve = ChargeCurve::default();
        curve.bins[3] = Some(PowerBin {
            mean_w: 28.5,
            variance: 0.7,
        });
        write_bin(&mut connection, "BAT0", 3, &curve).unwrap();

        assert_eq!(read_curve(&mut connection, "BAT0").unwrap(), curve);
    }
}
