use chrono::TimeDelta;
use diesel::{
    AsChangeset, QueryDsl, Queryable, RunQueryDsl, Selectable, SelectableHelper, SqliteConnection,
};
use sottomano_surfaces::shell_theme::indicator_state::{Activity, IndicatorState};
use sottomano_system_readings::{
    screen_brightness_color::solar_switch_schedule::SunEventOffsets,
    sqlite_state_store::{
        StoreError, flag_set_when, in_state_store, table_schema::shell_settings, with_state_store,
    },
};
use sottomano_toml_config::severity::Severity;

use crate::group_indicators::toggle_control::SwitchPosition;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoSwitchArming {
    Armed,
    Disarmed,
}

impl AutoSwitchArming {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            AutoSwitchArming::Armed => AutoSwitchArming::Disarmed,
            AutoSwitchArming::Disarmed => AutoSwitchArming::Armed,
        }
    }
}

impl From<AutoSwitchArming> for SwitchPosition {
    fn from(auto_switch_arming: AutoSwitchArming) -> Self {
        match auto_switch_arming {
            AutoSwitchArming::Armed => SwitchPosition::On,
            AutoSwitchArming::Disarmed => SwitchPosition::Off,
        }
    }
}

impl From<AutoSwitchArming> for IndicatorState {
    fn from(auto_switch_arming: AutoSwitchArming) -> Self {
        match auto_switch_arming {
            AutoSwitchArming::Armed => IndicatorState {
                activity: Activity::On,
                severity: Severity::Normal,
            },
            AutoSwitchArming::Disarmed => IndicatorState {
                activity: Activity::Off,
                severity: Severity::Normal,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DarkModeSchedule {
    pub auto_switch_arming: AutoSwitchArming,
    pub sun_event_offsets: SunEventOffsets,
}

impl Default for DarkModeSchedule {
    fn default() -> Self {
        Self {
            auto_switch_arming: AutoSwitchArming::Armed,
            sun_event_offsets: SunEventOffsets::default(),
        }
    }
}

#[derive(Queryable, Selectable, AsChangeset)]
#[diesel(table_name = shell_settings)]
struct DarkModeColumns {
    dark_mode_auto_switch: i32,
    sunrise_offset_seconds: i32,
    sunset_offset_seconds: i32,
}

impl From<DarkModeColumns> for DarkModeSchedule {
    fn from(columns: DarkModeColumns) -> Self {
        Self {
            auto_switch_arming: match columns.dark_mode_auto_switch {
                0 => AutoSwitchArming::Disarmed,
                _ => AutoSwitchArming::Armed,
            },
            sun_event_offsets: SunEventOffsets {
                sunrise_offset: TimeDelta::seconds(i64::from(columns.sunrise_offset_seconds)),
                sunset_offset: TimeDelta::seconds(i64::from(columns.sunset_offset_seconds)),
            },
        }
    }
}

impl TryFrom<DarkModeSchedule> for DarkModeColumns {
    type Error = StoreError;

    fn try_from(schedule: DarkModeSchedule) -> Result<Self, StoreError> {
        Ok(Self {
            dark_mode_auto_switch: flag_set_when(
                schedule.auto_switch_arming,
                AutoSwitchArming::Armed,
            ),
            sunrise_offset_seconds: schedule
                .sun_event_offsets
                .sunrise_offset
                .num_seconds()
                .try_into()?,
            sunset_offset_seconds: schedule
                .sun_event_offsets
                .sunset_offset
                .num_seconds()
                .try_into()?,
        })
    }
}

pub async fn load() -> DarkModeSchedule {
    with_state_store("dark mode schedule: load failed", read_schedule)
        .await
        .unwrap_or_default()
}

pub async fn save(schedule: DarkModeSchedule) -> Result<(), StoreError> {
    in_state_store(move |connection| write_schedule(connection, schedule)).await
}

fn read_schedule(connection: &mut SqliteConnection) -> Result<DarkModeSchedule, StoreError> {
    Ok(shell_settings::table
        .select(DarkModeColumns::as_select())
        .first(connection)?
        .into())
}

fn write_schedule(
    connection: &mut SqliteConnection,
    schedule: DarkModeSchedule,
) -> Result<(), StoreError> {
    diesel::update(shell_settings::table)
        .set(DarkModeColumns::try_from(schedule)?)
        .execute(connection)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;
    use sottomano_system_readings::{
        screen_brightness_color::solar_switch_schedule::SunEventOffsets,
        sqlite_state_store::migrated_in_memory_store,
    };

    use super::{AutoSwitchArming, DarkModeSchedule, read_schedule, write_schedule};

    #[test]
    fn a_fresh_store_holds_the_default_schedule() {
        assert_eq!(
            read_schedule(&mut migrated_in_memory_store()).unwrap(),
            DarkModeSchedule::default()
        );
    }

    #[test]
    fn a_schedule_survives_a_round_trip() {
        let mut connection = migrated_in_memory_store();
        let schedule = DarkModeSchedule {
            auto_switch_arming: AutoSwitchArming::Disarmed,
            sun_event_offsets: SunEventOffsets {
                sunrise_offset: TimeDelta::minutes(-30),
                sunset_offset: TimeDelta::minutes(45),
            },
        };
        write_schedule(&mut connection, schedule).unwrap();
        assert_eq!(read_schedule(&mut connection).unwrap(), schedule);
    }
}
