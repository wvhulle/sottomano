use chrono::{DateTime, Duration, Utc};
use diesel::{ExpressionMethods, Insertable, Queryable, RunQueryDsl, SqliteConnection};
use sottomano_db_migrations::table_schema::app_launches;
use sottomano_system_readings::{
    desktop_windows_apps::app_launch_history::{Launch, LaunchWorkspace},
    sqlite_state_store::{StoreError, with_state_store},
};

const TTL_DAYS: i64 = 60;

#[derive(Queryable, Insertable)]
#[diesel(table_name = app_launches)]
struct StoredLaunch {
    workspace_name: String,
    app_id: String,
    launched_at: String,
}

impl From<&Launch> for StoredLaunch {
    fn from(launch: &Launch) -> Self {
        Self {
            workspace_name: launch.workspace.stored_name().to_owned(),
            app_id: launch.app_id.clone(),
            launched_at: launch.launched_at.to_rfc3339(),
        }
    }
}

impl TryFrom<StoredLaunch> for Launch {
    type Error = chrono::ParseError;

    fn try_from(stored: StoredLaunch) -> Result<Self, chrono::ParseError> {
        Ok(Self {
            launched_at: stored.launched_at.parse()?,
            workspace: LaunchWorkspace::from(stored.workspace_name),
            app_id: stored.app_id,
        })
    }
}

pub async fn load(now: DateTime<Utc>) -> Vec<Launch> {
    with_state_store("launch store: load failed", move |connection| {
        read_launches(connection, now)
    })
    .await
    .unwrap_or_default()
}

pub async fn record(launch: Launch) {
    with_state_store("launch store: record failed", move |connection| {
        write_launch(connection, &launch)
    })
    .await;
}

fn read_launches(
    connection: &mut SqliteConnection,
    now: DateTime<Utc>,
) -> Result<Vec<Launch>, StoreError> {
    let cutoff = (now - Duration::days(TTL_DAYS)).to_rfc3339();
    diesel::delete(app_launches::table)
        .filter(app_launches::launched_at.lt(cutoff))
        .execute(connection)?;
    Ok(app_launches::table
        .load::<StoredLaunch>(connection)?
        .into_iter()
        .filter_map(|stored| {
            Launch::try_from(stored)
                .inspect_err(|error| {
                    tracing::warn!(error = %error, "launch store: skipping a stored launch");
                })
                .ok()
        })
        .collect())
}

fn write_launch(connection: &mut SqliteConnection, launch: &Launch) -> Result<(), StoreError> {
    diesel::insert_or_ignore_into(app_launches::table)
        .values(StoredLaunch::from(launch))
        .execute(connection)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, Duration, Utc};
    use sottomano_system_readings::sqlite_state_store::migrated_in_memory_store;

    use super::{Launch, LaunchWorkspace, read_launches, write_launch};

    const LOADED_AT: DateTime<Utc> = DateTime::UNIX_EPOCH;

    fn firefox_on_web(minutes_ago: i64) -> Launch {
        Launch {
            workspace: LaunchWorkspace::Named("web".to_owned()),
            app_id: "firefox".to_owned(),
            launched_at: LOADED_AT - Duration::minutes(minutes_ago),
        }
    }

    #[test]
    fn a_launch_survives_a_round_trip() {
        let mut connection = migrated_in_memory_store();
        let launch = firefox_on_web(0);
        write_launch(&mut connection, &launch).unwrap();

        assert_eq!(
            read_launches(&mut connection, LOADED_AT).unwrap(),
            vec![launch]
        );
    }

    #[test]
    fn a_launch_on_an_unnamed_workspace_survives_a_round_trip() {
        let mut connection = migrated_in_memory_store();
        let launch = Launch {
            workspace: LaunchWorkspace::Unnamed,
            ..firefox_on_web(0)
        };
        write_launch(&mut connection, &launch).unwrap();

        assert_eq!(
            read_launches(&mut connection, LOADED_AT).unwrap(),
            vec![launch]
        );
    }

    #[test]
    fn repeated_launches_accumulate() {
        let mut connection = migrated_in_memory_store();
        write_launch(&mut connection, &firefox_on_web(5)).unwrap();
        write_launch(&mut connection, &firefox_on_web(0)).unwrap();

        assert_eq!(read_launches(&mut connection, LOADED_AT).unwrap().len(), 2);
    }
}
