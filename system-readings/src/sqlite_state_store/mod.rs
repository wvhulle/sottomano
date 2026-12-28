pub mod table_schema;
pub mod write_rate_limit;

use std::{env, fs, io, num::TryFromIntError, path::PathBuf, time::Duration};

use chrono::ParseError;
use diesel::{
    Connection, ConnectionError, SqliteConnection, connection::SimpleConnection,
    result::Error as DieselError,
};
use diesel_migrations::{EmbeddedMigrations, MigrationError, MigrationHarness, embed_migrations};

use crate::{
    battery_power_profiles::power_profiles_daemon::UnknownProfile,
    blocking_background_work::{Panicked, blocking_poll},
    login_session_presence::idle_session_actions::UnknownIdleAction,
};

#[derive(Debug, thiserror::Error)]
#[error("stored {column} {stored:?} names no known variant")]
pub struct UnknownStoredName {
    pub column: &'static str,
    pub stored: String,
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("no state directory")]
    MissingStateDirectory,
    #[error("creating state directory failed: {0}")]
    CreateDirectory(#[from] io::Error),
    #[error("opening the state store failed: {0}")]
    Connect(#[from] ConnectionError),
    #[error("database error: {0}")]
    Database(#[from] DieselError),
    #[error("schema migration failed: {0}")]
    Migration(#[from] MigrationError),
    #[error("schema migration failed: {reason}")]
    UnrecognizedMigration { reason: String },
    #[error("stored number is out of range: {0}")]
    OutOfRange(#[from] TryFromIntError),
    #[error("stored date or time is malformed: {0}")]
    MalformedTime(#[from] ParseError),
    #[error("stored {0}")]
    UnknownProfile(#[from] UnknownProfile),
    #[error("{0}")]
    UnknownIdleAction(#[from] UnknownIdleAction),
    #[error("{0}")]
    UnknownStoredName(#[from] UnknownStoredName),
    #[error("stored node path is malformed: {0}")]
    MalformedNodePath(#[from] serde_json::Error),
    #[error("state store path {} is not unicode", .0.display())]
    NonUnicodePath(PathBuf),
    #[error("{0}")]
    Panicked(#[from] Panicked),
}

const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");

const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

#[cfg(any(test, feature = "test-support"))]
#[must_use]
pub fn migrated_in_memory_store() -> SqliteConnection {
    let mut connection = SqliteConnection::establish(":memory:").unwrap();
    connection.run_pending_migrations(MIGRATIONS).unwrap();
    connection
}

pub fn migrate_state_store() -> Result<(), StoreError> {
    connect_state_store()?
        .run_pending_migrations(MIGRATIONS)
        .map_err(
            |erased_failure| match erased_failure.downcast::<DieselError>() {
                Ok(database_failure) => StoreError::Database(*database_failure),
                Err(erased_failure) => match erased_failure.downcast::<MigrationError>() {
                    Ok(migration_failure) => StoreError::Migration(*migration_failure),
                    Err(unrecognized_failure) => StoreError::UnrecognizedMigration {
                        reason: unrecognized_failure.to_string(),
                    },
                },
            },
        )?;
    Ok(())
}

pub async fn with_state_store<T: Send + 'static>(
    label: &str,
    work: impl FnOnce(&mut SqliteConnection) -> Result<T, StoreError> + Send + 'static,
) -> Option<T> {
    in_state_store(work)
        .await
        .inspect_err(|error| tracing::warn!(%label, %error, "state store write failed"))
        .ok()
}

pub async fn in_state_store<T: Send + 'static>(
    work: impl FnOnce(&mut SqliteConnection) -> Result<T, StoreError> + Send + 'static,
) -> Result<T, StoreError> {
    blocking_poll(move || work(&mut connect_state_store()?)).await
}

#[must_use]
pub fn flag_set_when<State: PartialEq + Copy>(state: State, set_state: State) -> i32 {
    i32::from(state == set_state)
}

fn connect_state_store() -> Result<SqliteConnection, StoreError> {
    let path = db_path().ok_or(StoreError::MissingStateDirectory)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let path_text = path
        .to_str()
        .ok_or_else(|| StoreError::NonUnicodePath(path.clone()))?;
    let mut connection = SqliteConnection::establish(path_text)?;
    connection.batch_execute(&format!(
        "PRAGMA busy_timeout = {}",
        BUSY_TIMEOUT.as_millis()
    ))?;
    Ok(connection)
}

fn db_path() -> Option<PathBuf> {
    let state = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))?;
    Some(state.join("sottomano/state.db"))
}
