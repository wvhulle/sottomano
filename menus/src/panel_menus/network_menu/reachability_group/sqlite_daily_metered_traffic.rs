use std::ops::Add;

use bytesize::ByteSize;
use chrono::{Datelike, Months, NaiveDate};
use diesel::{
    ExpressionMethods, Insertable, OptionalExtension, QueryDsl, Queryable, RunQueryDsl,
    SqliteConnection, dsl::sql, sql_types::BigInt, upsert::excluded,
};
use sottomano_db_migrations::table_schema::daily_metered_traffic;
use sottomano_system_readings::sqlite_state_store::{StoreError, with_state_store};

const DAY_FORMAT: &str = "%Y-%m-%d";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TransferTotals {
    pub received: ByteSize,
    pub sent: ByteSize,
}

impl Add for TransferTotals {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            received: self.received + other.received,
            sent: self.sent + other.sent,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeteredVolumeTotals {
    pub today: TransferTotals,
    pub cycle: TransferTotals,
    pub counting_since: NaiveDate,
}

impl MeteredVolumeTotals {
    #[must_use]
    pub fn starting(today: NaiveDate) -> Self {
        Self {
            today: TransferTotals::default(),
            cycle: TransferTotals::default(),
            counting_since: today,
        }
    }

    #[must_use]
    pub fn with_unsaved(self, unsaved: TransferTotals) -> Self {
        Self {
            today: self.today + unsaved,
            cycle: self.cycle + unsaved,
            ..self
        }
    }
}

#[must_use]
pub fn cycle_start(today: NaiveDate, cycle_start_day: u32) -> NaiveDate {
    let this_month_start = today.with_day(cycle_start_day).unwrap_or(today);
    if today.day() >= cycle_start_day {
        this_month_start
    } else {
        this_month_start
            .checked_sub_months(Months::new(1))
            .unwrap_or(this_month_start)
    }
}

#[derive(Insertable)]
#[diesel(table_name = daily_metered_traffic)]
struct NewDayTraffic {
    day: String,
    received_bytes: i64,
    sent_bytes: i64,
}

#[derive(Queryable)]
struct SummedTraffic {
    received_bytes: i64,
    sent_bytes: i64,
}

impl TryFrom<SummedTraffic> for TransferTotals {
    type Error = StoreError;

    fn try_from(summed: SummedTraffic) -> Result<Self, StoreError> {
        Ok(Self {
            received: ByteSize::b(summed.received_bytes.try_into()?),
            sent: ByteSize::b(summed.sent_bytes.try_into()?),
        })
    }
}

pub async fn add_and_reload(
    today: NaiveDate,
    cycle_start_day: u32,
    transferred: TransferTotals,
) -> MeteredVolumeTotals {
    with_state_store("metered volume: save failed", move |connection| {
        add_transferred(connection, today, transferred)?;
        read_totals(connection, today, cycle_start(today, cycle_start_day))
    })
    .await
    .unwrap_or_else(|| MeteredVolumeTotals::starting(today))
}

pub async fn load(today: NaiveDate, cycle_start_day: u32) -> MeteredVolumeTotals {
    with_state_store("metered volume: load failed", move |connection| {
        read_totals(connection, today, cycle_start(today, cycle_start_day))
    })
    .await
    .unwrap_or_else(|| MeteredVolumeTotals::starting(today))
}

fn stored_bytes(size: ByteSize) -> i64 {
    i64::try_from(size.as_u64()).expect("a metered transfer total is below 8 EiB")
}

fn add_transferred(
    connection: &mut SqliteConnection,
    day: NaiveDate,
    transferred: TransferTotals,
) -> Result<(), StoreError> {
    diesel::insert_into(daily_metered_traffic::table)
        .values(NewDayTraffic {
            day: day.format(DAY_FORMAT).to_string(),
            received_bytes: stored_bytes(transferred.received),
            sent_bytes: stored_bytes(transferred.sent),
        })
        .on_conflict(daily_metered_traffic::day)
        .do_update()
        .set(
            (
                daily_metered_traffic::received_bytes.eq(daily_metered_traffic::received_bytes
                    + excluded(daily_metered_traffic::received_bytes)),
                daily_metered_traffic::sent_bytes
                    .eq(daily_metered_traffic::sent_bytes
                        + excluded(daily_metered_traffic::sent_bytes)),
            ),
        )
        .execute(connection)?;
    Ok(())
}

fn summed_since(
    connection: &mut SqliteConnection,
    first_day: NaiveDate,
    last_day: NaiveDate,
) -> Result<TransferTotals, StoreError> {
    daily_metered_traffic::table
        .filter(daily_metered_traffic::day.ge(first_day.format(DAY_FORMAT).to_string()))
        .filter(daily_metered_traffic::day.le(last_day.format(DAY_FORMAT).to_string()))
        .select((
            sql::<BigInt>("COALESCE(SUM(received_bytes), 0)"),
            sql::<BigInt>("COALESCE(SUM(sent_bytes), 0)"),
        ))
        .first::<SummedTraffic>(connection)?
        .try_into()
}

fn first_counted_day(connection: &mut SqliteConnection) -> Result<Option<NaiveDate>, StoreError> {
    Ok(daily_metered_traffic::table
        .order(daily_metered_traffic::day)
        .select(daily_metered_traffic::day)
        .first::<String>(connection)
        .optional()?
        .map(|first_day| NaiveDate::parse_from_str(&first_day, DAY_FORMAT))
        .transpose()?)
}

fn read_totals(
    connection: &mut SqliteConnection,
    today: NaiveDate,
    cycle_first_day: NaiveDate,
) -> Result<MeteredVolumeTotals, StoreError> {
    Ok(MeteredVolumeTotals {
        today: summed_since(connection, today, today)?,
        cycle: summed_since(connection, cycle_first_day, today)?,
        counting_since: first_counted_day(connection)?.unwrap_or(today),
    })
}

#[cfg(test)]
mod tests {
    use sottomano_system_readings::sqlite_state_store::migrated_in_memory_store;

    use super::*;

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    fn totals(received: u64, sent: u64) -> TransferTotals {
        TransferTotals {
            received: ByteSize::b(received),
            sent: ByteSize::b(sent),
        }
    }

    #[test]
    fn cycle_starts_this_month_once_its_day_has_come() {
        assert_eq!(cycle_start(date(2026, 10, 20), 15), date(2026, 10, 15));
        assert_eq!(cycle_start(date(2026, 10, 15), 15), date(2026, 10, 15));
    }

    #[test]
    fn cycle_starts_last_month_before_its_day() {
        assert_eq!(cycle_start(date(2026, 10, 3), 15), date(2026, 9, 15));
        assert_eq!(cycle_start(date(2026, 1, 3), 15), date(2025, 12, 15));
    }

    #[test]
    fn additions_on_one_day_accumulate() {
        let mut connection = migrated_in_memory_store();
        let today = date(2026, 10, 28);
        add_transferred(&mut connection, today, totals(100, 10)).unwrap();
        add_transferred(&mut connection, today, totals(50, 5)).unwrap();
        let read_back = read_totals(&mut connection, today, date(2026, 10, 1)).unwrap();
        assert_eq!(read_back.today, totals(150, 15));
        assert_eq!(read_back.counting_since, today);
    }

    #[test]
    fn cycle_sums_only_days_since_its_start() {
        let mut connection = migrated_in_memory_store();
        add_transferred(&mut connection, date(2026, 9, 30), totals(1_000, 100)).unwrap();
        add_transferred(&mut connection, date(2026, 10, 2), totals(200, 20)).unwrap();
        add_transferred(&mut connection, date(2026, 10, 28), totals(30, 3)).unwrap();
        let read_back =
            read_totals(&mut connection, date(2026, 10, 28), date(2026, 10, 1)).unwrap();
        assert_eq!(read_back.today, totals(30, 3));
        assert_eq!(read_back.cycle, totals(230, 23));
        assert_eq!(read_back.counting_since, date(2026, 9, 30));
    }

    #[test]
    fn empty_store_counts_from_today() {
        let mut connection = migrated_in_memory_store();
        let today = date(2026, 10, 28);
        let read_back = read_totals(&mut connection, today, date(2026, 10, 1)).unwrap();
        assert_eq!(read_back, MeteredVolumeTotals::starting(today));
    }
}
