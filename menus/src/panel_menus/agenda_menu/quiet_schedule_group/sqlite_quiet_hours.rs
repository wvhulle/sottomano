use std::time::Duration;

use chrono::{NaiveTime, TimeDelta, Timelike};
use diesel::{
    AsChangeset, ExpressionMethods, QueryDsl, Queryable, RunQueryDsl, Selectable, SelectableHelper,
    SqliteConnection,
};
use sottomano_db_migrations::table_schema::shell_settings;
use sottomano_system_readings::sqlite_state_store::{
    StoreError, flag_set_when, in_state_store, with_state_store,
};

use crate::{
    group_indicators::slider_control::SliderActivity,
    panel_menus::agenda_menu::quiet_schedule_group::quiet_window::QuietScheduleAdherence,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenOffWhileQuiet {
    After(Duration),
    FollowsIdleTimer,
}

impl From<ScreenOffWhileQuiet> for SliderActivity {
    fn from(screen_off: ScreenOffWhileQuiet) -> Self {
        match screen_off {
            ScreenOffWhileQuiet::After(_) => SliderActivity::Active,
            ScreenOffWhileQuiet::FollowsIdleTimer => SliderActivity::Inactive,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuietHoursSchedule {
    pub schedule_adherence: QuietScheduleAdherence,
    pub start: NaiveTime,
    pub end: NaiveTime,
    pub screen_off: ScreenOffWhileQuiet,
}

impl Default for QuietHoursSchedule {
    fn default() -> Self {
        Self {
            schedule_adherence: QuietScheduleAdherence::Followed,
            start: NaiveTime::MIN + TimeDelta::hours(23),
            end: NaiveTime::MIN + TimeDelta::hours(7),
            screen_off: ScreenOffWhileQuiet::After(Duration::from_mins(1)),
        }
    }
}

const AFTER_DELAY: &str = "after_delay";
const FOLLOW_IDLE_TIMER: &str = "follow_idle_timer";

#[derive(Queryable, Selectable)]
#[diesel(table_name = shell_settings)]
struct QuietScheduleColumns {
    #[diesel(column_name = quiet_schedule_followed)]
    schedule_followed: i64,
    #[diesel(column_name = quiet_start_minute)]
    start_minute: i64,
    #[diesel(column_name = quiet_end_minute)]
    end_minute: i64,
    #[diesel(column_name = quiet_screen_off_rule)]
    screen_off_rule: String,
    #[diesel(column_name = quiet_screen_off_seconds)]
    screen_off_seconds: i64,
}

#[derive(AsChangeset)]
#[diesel(table_name = shell_settings)]
struct QuietWindowChange {
    #[diesel(column_name = quiet_schedule_followed)]
    schedule_followed: i64,
    #[diesel(column_name = quiet_start_minute)]
    start_minute: i64,
    #[diesel(column_name = quiet_end_minute)]
    end_minute: i64,
}

impl TryFrom<QuietScheduleColumns> for QuietHoursSchedule {
    type Error = StoreError;

    fn try_from(columns: QuietScheduleColumns) -> Result<Self, StoreError> {
        Ok(Self {
            schedule_adherence: match columns.schedule_followed {
                0 => QuietScheduleAdherence::Ignored,
                _ => QuietScheduleAdherence::Followed,
            },
            start: time_of_minutes(columns.start_minute),
            end: time_of_minutes(columns.end_minute),
            screen_off: match columns.screen_off_rule.as_str() {
                AFTER_DELAY => ScreenOffWhileQuiet::After(Duration::from_secs(
                    columns.screen_off_seconds.try_into()?,
                )),
                _ => ScreenOffWhileQuiet::FollowsIdleTimer,
            },
        })
    }
}

pub async fn load() -> QuietHoursSchedule {
    with_state_store("quiet hours schedule: load failed", read_schedule)
        .await
        .unwrap_or_default()
}

pub async fn save(schedule: QuietHoursSchedule) -> Result<(), StoreError> {
    in_state_store(move |connection| write_schedule(connection, schedule)).await
}

fn minutes_since_midnight(time: NaiveTime) -> i64 {
    i64::from(time.hour() * 60 + time.minute())
}

fn time_of_minutes(minutes: i64) -> NaiveTime {
    NaiveTime::MIN + TimeDelta::minutes(minutes)
}

fn read_schedule(connection: &mut SqliteConnection) -> Result<QuietHoursSchedule, StoreError> {
    shell_settings::table
        .select(QuietScheduleColumns::as_select())
        .first(connection)?
        .try_into()
}

fn write_schedule(
    connection: &mut SqliteConnection,
    schedule: QuietHoursSchedule,
) -> Result<(), StoreError> {
    let window_change = QuietWindowChange {
        schedule_followed: flag_set_when(
            schedule.schedule_adherence,
            QuietScheduleAdherence::Followed,
        ),
        start_minute: minutes_since_midnight(schedule.start),
        end_minute: minutes_since_midnight(schedule.end),
    };
    match schedule.screen_off {
        ScreenOffWhileQuiet::After(delay) => diesel::update(shell_settings::table)
            .set((
                window_change,
                shell_settings::quiet_screen_off_rule.eq(AFTER_DELAY),
                shell_settings::quiet_screen_off_seconds.eq(i64::try_from(delay.as_secs())?),
            ))
            .execute(connection)?,
        ScreenOffWhileQuiet::FollowsIdleTimer => diesel::update(shell_settings::table)
            .set((
                window_change,
                shell_settings::quiet_screen_off_rule.eq(FOLLOW_IDLE_TIMER),
            ))
            .execute(connection)?,
    };
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use chrono::NaiveTime;
    use sottomano_system_readings::sqlite_state_store::migrated_in_memory_store;

    use super::{QuietHoursSchedule, ScreenOffWhileQuiet, read_schedule, write_schedule};
    use crate::panel_menus::agenda_menu::quiet_schedule_group::quiet_window::QuietScheduleAdherence;

    #[test]
    fn a_fresh_store_holds_the_default_schedule() {
        assert_eq!(
            read_schedule(&mut migrated_in_memory_store()).unwrap(),
            QuietHoursSchedule::default()
        );
    }

    #[test]
    fn schedule_survives_a_round_trip() {
        let mut connection = migrated_in_memory_store();
        let schedule = QuietHoursSchedule {
            schedule_adherence: QuietScheduleAdherence::Ignored,
            start: NaiveTime::from_hms_opt(22, 15, 0).unwrap(),
            end: NaiveTime::from_hms_opt(6, 45, 0).unwrap(),
            screen_off: ScreenOffWhileQuiet::After(Duration::from_secs(30)),
        };
        write_schedule(&mut connection, schedule).unwrap();

        assert_eq!(read_schedule(&mut connection).unwrap(), schedule);
    }

    #[test]
    fn following_the_idle_timer_survives_a_round_trip() {
        let mut connection = migrated_in_memory_store();
        let schedule = QuietHoursSchedule {
            screen_off: ScreenOffWhileQuiet::FollowsIdleTimer,
            ..QuietHoursSchedule::default()
        };
        write_schedule(&mut connection, schedule).unwrap();

        assert_eq!(read_schedule(&mut connection).unwrap(), schedule);
    }
}
