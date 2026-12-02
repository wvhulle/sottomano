pub mod table_schema;

#[cfg(test)]
mod schema_constraint_tests;
#[cfg(test)]
mod schema_migration_tests;

use std::{error::Error, num::ParseIntError};

use diesel::{
    RunQueryDsl, SqliteConnection,
    dsl::sql,
    migration::{Migration, MigrationConnection, MigrationSource},
    result::Error as DieselError,
    sql_query,
    sql_types::{BigInt, Text},
    sqlite::Sqlite,
};
use diesel_migrations::{EmbeddedMigrations, MigrationHarness, embed_migrations};

const SCHEMA_MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");

const LAST_VERSION_BEFORE_DIESEL: i64 = 20;
const DIESEL_MANAGED_VERSION: i64 = 21;

#[derive(Debug, thiserror::Error)]
pub enum MigrationError {
    #[error("database error: {0}")]
    Database(#[from] DieselError),
    #[error("applying a schema migration failed: {0}")]
    Harness(#[from] Box<dyn Error + Send + Sync>),
    #[error("the store is at schema version {found}, newer than the latest known version {known}")]
    NewerSchema { found: i64, known: i64 },
    #[error("a recorded schema version is not a number: {0}")]
    MalformedVersion(#[from] ParseIntError),
}

pub fn apply_pending_migrations(connection: &mut SqliteConnection) -> Result<(), MigrationError> {
    let known_version = latest_known_version()?;
    if user_version(connection)? == DIESEL_MANAGED_VERSION
        && latest_applied_version(connection)? == known_version
    {
        return Ok(());
    }
    connection.immediate_transaction(|connection| {
        adopt_numbered_versions(connection, known_version)?;
        let applied_version = latest_applied_version(connection)?;
        if applied_version > known_version {
            return Err(MigrationError::NewerSchema {
                found: applied_version,
                known: known_version,
            });
        }
        connection.run_pending_migrations(SCHEMA_MIGRATIONS)?;
        Ok(())
    })
}

fn adopt_numbered_versions(
    connection: &mut SqliteConnection,
    known_version: i64,
) -> Result<(), MigrationError> {
    let numbered_version = user_version(connection)?;
    if numbered_version > DIESEL_MANAGED_VERSION {
        return Err(MigrationError::NewerSchema {
            found: numbered_version,
            known: known_version,
        });
    }
    if numbered_version > LAST_VERSION_BEFORE_DIESEL {
        return Ok(());
    }
    connection.setup()?;
    (1..=numbered_version).try_for_each(|version| -> Result<(), MigrationError> {
        sql_query("INSERT OR IGNORE INTO __diesel_schema_migrations (version) VALUES (?)")
            .bind::<Text, _>(format!("{version:04}"))
            .execute(connection)?;
        Ok(())
    })
}

fn user_version(connection: &mut SqliteConnection) -> Result<i64, MigrationError> {
    Ok(sql::<BigInt>("SELECT user_version FROM pragma_user_version").get_result(connection)?)
}

fn latest_applied_version(connection: &mut SqliteConnection) -> Result<i64, MigrationError> {
    let applied_versions = connection
        .applied_migrations()?
        .into_iter()
        .map(|version| version.to_string().parse())
        .collect::<Result<Vec<i64>, _>>()?;
    Ok(applied_versions.into_iter().max().unwrap_or_default())
}

fn latest_known_version() -> Result<i64, MigrationError> {
    let migrations: Vec<Box<dyn Migration<Sqlite>>> = SCHEMA_MIGRATIONS.migrations()?;
    let known_versions = migrations
        .iter()
        .map(|migration| migration.name().version().to_string().parse())
        .collect::<Result<Vec<i64>, _>>()?;
    Ok(known_versions.into_iter().max().unwrap_or_default())
}
