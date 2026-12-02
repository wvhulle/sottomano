use chrono::{DateTime, Duration, Utc};
use sottomano_system_readings::{
    desktop_windows_apps::app_launch_history::{Launch, LaunchWorkspace},
    sqlite_state_store::{Columns, StoreError, with_state_store},
};

const TTL_DAYS: i64 = 60;

pub async fn load(now: DateTime<Utc>) -> Vec<Launch> {
    with_state_store("launch store: load failed", async |connection| {
        read_launches(connection, now).await
    })
    .await
    .unwrap_or_default()
}

pub async fn record(launch: Launch) {
    with_state_store("launch store: record failed", async |connection| {
        write_launch(connection, &launch).await
    })
    .await;
}

async fn read_launches(
    connection: &turso::Connection,
    now: DateTime<Utc>,
) -> Result<Vec<Launch>, StoreError> {
    let cutoff = (now - Duration::days(TTL_DAYS)).to_rfc3339();
    connection
        .execute(
            "DELETE FROM launch_events WHERE launched_at < ?1",
            (cutoff,),
        )
        .await?;
    let mut rows = connection
        .query(
            "SELECT workspace, app_id, launched_at FROM launch_events",
            (),
        )
        .await?;
    let columns = Columns::from(&rows);
    let mut launches = Vec::new();
    while let Some(row) = rows.next().await? {
        let Ok(launched_at) = DateTime::parse_from_rfc3339(&columns.text(&row, "launched_at")?)
        else {
            continue;
        };
        launches.push(Launch {
            workspace: LaunchWorkspace::from(columns.text(&row, "workspace")?),
            app_id: columns.text(&row, "app_id")?,
            launched_at: launched_at.with_timezone(&Utc),
        });
    }
    Ok(launches)
}

async fn write_launch(connection: &turso::Connection, launch: &Launch) -> Result<(), StoreError> {
    connection
        .execute(
            "INSERT INTO launch_events (workspace, app_id, launched_at) VALUES (?1, ?2, ?3) ON \
             CONFLICT DO NOTHING",
            (
                launch.workspace.stored_name().to_owned(),
                launch.app_id.clone(),
                launch.launched_at.to_rfc3339(),
            ),
        )
        .await?;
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

    #[tokio::test]
    async fn a_launch_survives_a_round_trip() {
        let connection = migrated_in_memory_store().await;
        let launch = firefox_on_web(0);
        write_launch(&connection, &launch).await.unwrap();

        assert_eq!(
            read_launches(&connection, LOADED_AT).await.unwrap(),
            vec![launch]
        );
    }

    #[tokio::test]
    async fn a_launch_on_an_unnamed_workspace_survives_a_round_trip() {
        let connection = migrated_in_memory_store().await;
        let launch = Launch {
            workspace: LaunchWorkspace::Unnamed,
            ..firefox_on_web(0)
        };
        write_launch(&connection, &launch).await.unwrap();

        assert_eq!(
            read_launches(&connection, LOADED_AT).await.unwrap(),
            vec![launch]
        );
    }

    #[tokio::test]
    async fn repeated_launches_accumulate() {
        let connection = migrated_in_memory_store().await;
        write_launch(&connection, &firefox_on_web(5)).await.unwrap();
        write_launch(&connection, &firefox_on_web(0)).await.unwrap();

        assert_eq!(
            read_launches(&connection, LOADED_AT).await.unwrap().len(),
            2
        );
    }
}
