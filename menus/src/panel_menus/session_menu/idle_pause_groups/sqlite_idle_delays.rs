use std::{collections::HashMap, time::Duration};

use diesel::{Insertable, Queryable, RunQueryDsl, SqliteConnection};
use sottomano_db_migrations::table_schema::idle_action_delays;
use sottomano_system_readings::{
    login_session_presence::idle_session_actions::IdleAction,
    sqlite_state_store::{StoreError, in_state_store, with_state_store},
};

use crate::panel_menus::session_menu::idle_pause_groups::idle_notify_ladder::IdleTimeout;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Timeouts {
    enabled_timeouts: HashMap<IdleAction, Duration>,
}

impl FromIterator<(IdleAction, Duration)> for Timeouts {
    fn from_iter<Enabled: IntoIterator<Item = (IdleAction, Duration)>>(enabled: Enabled) -> Self {
        Self {
            enabled_timeouts: enabled.into_iter().collect(),
        }
    }
}

impl Timeouts {
    #[must_use]
    pub fn timeout_for(&self, action: IdleAction) -> IdleTimeout {
        match self.enabled_timeouts.get(&action) {
            Some(timeout) => IdleTimeout::After(*timeout),
            None => IdleTimeout::Never,
        }
    }
}

fn idle_action_store_key(action: IdleAction) -> &'static str {
    match action {
        IdleAction::Lock => "lock_user",
        IdleAction::ScreenOff => "screen_off",
        IdleAction::Sleep => "sleep",
        IdleAction::Hibernate => "hibernate",
        IdleAction::PowerOff => "power_down",
    }
}

#[derive(Queryable)]
struct StoredDelay {
    idle_action: String,
    delay_seconds: i64,
}

#[derive(Insertable)]
#[diesel(table_name = idle_action_delays)]
struct NewDelay {
    idle_action: &'static str,
    delay_seconds: i64,
}

pub async fn load() -> Timeouts {
    with_state_store("idle timeouts: load failed", read_timeouts)
        .await
        .unwrap_or_default()
}

pub async fn save(timeouts: Timeouts) -> Result<(), StoreError> {
    in_state_store(move |connection| write_timeouts(connection, &timeouts)).await
}

fn read_timeouts(connection: &mut SqliteConnection) -> Result<Timeouts, StoreError> {
    idle_action_delays::table
        .load::<StoredDelay>(connection)?
        .into_iter()
        .filter_map(|stored| {
            let action = IdleAction::ALL
                .into_iter()
                .find(|action| idle_action_store_key(*action) == stored.idle_action)?;
            Some(
                u64::try_from(stored.delay_seconds)
                    .map(|seconds| (action, Duration::from_secs(seconds))),
            )
        })
        .collect::<Result<Timeouts, _>>()
        .map_err(StoreError::from)
}

fn write_timeouts(
    connection: &mut SqliteConnection,
    timeouts: &Timeouts,
) -> Result<(), StoreError> {
    let new_delays = timeouts
        .enabled_timeouts
        .iter()
        .map(|(action, delay)| {
            Ok(NewDelay {
                idle_action: idle_action_store_key(*action),
                delay_seconds: i64::try_from(delay.as_secs())?,
            })
        })
        .collect::<Result<Vec<_>, StoreError>>()?;
    connection.immediate_transaction(|connection| {
        diesel::delete(idle_action_delays::table).execute(connection)?;
        diesel::insert_into(idle_action_delays::table)
            .values(new_delays)
            .execute(connection)?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use sottomano_system_readings::{
        login_session_presence::idle_session_actions::IdleAction,
        sqlite_state_store::migrated_in_memory_store,
    };

    use super::{Timeouts, read_timeouts, write_timeouts};

    #[test]
    fn timeouts_survive_a_round_trip() {
        let mut connection = migrated_in_memory_store();
        let timeouts = Timeouts::from_iter([
            (IdleAction::Lock, Duration::from_secs(60)),
            (IdleAction::Sleep, Duration::from_secs(600)),
            (IdleAction::Hibernate, Duration::from_mins(30)),
            (IdleAction::PowerOff, Duration::from_secs(3600)),
        ]);
        write_timeouts(&mut connection, &timeouts).unwrap();

        assert_eq!(read_timeouts(&mut connection).unwrap(), timeouts);
    }

    #[test]
    fn a_fresh_store_locks_and_blanks_together_then_sleeps_but_never_hibernates() {
        let mut connection = migrated_in_memory_store();

        assert_eq!(
            read_timeouts(&mut connection).unwrap(),
            Timeouts::from_iter([
                (IdleAction::Lock, Duration::from_mins(5)),
                (IdleAction::ScreenOff, Duration::ZERO),
                (IdleAction::Sleep, Duration::from_mins(15)),
            ])
        );
    }

    #[test]
    fn disabling_every_timeout_survives_a_reload() {
        let mut connection = migrated_in_memory_store();
        write_timeouts(&mut connection, &Timeouts::default()).unwrap();

        assert_eq!(read_timeouts(&mut connection).unwrap(), Timeouts::default());
    }
}
