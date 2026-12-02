use std::time::{Duration, SystemTime, UNIX_EPOCH};

use diesel::{
    ExpressionMethods, Insertable, OptionalExtension, QueryDsl, Queryable, RunQueryDsl,
    SqliteConnection,
};
use sottomano_db_migrations::table_schema::rate_limit_backoffs;

use crate::{
    sqlite_state_store::{StoreError, in_state_store, with_state_store},
    system_protocol_clients::http_json_client::StatusExplanation,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backoff {
    pub retry_after_unix: i64,
    pub attempts: u32,
    pub status: u16,
    pub message: StatusExplanation,
}

impl Backoff {
    #[must_use]
    pub fn remaining(&self) -> Option<Duration> {
        let seconds = self.retry_after_unix.checked_sub(now_unix())?;
        (seconds > 0).then(|| Duration::from_secs(seconds.unsigned_abs()))
    }
}

#[derive(Queryable, Insertable)]
#[diesel(table_name = rate_limit_backoffs)]
struct StoredBackoff {
    api_source: String,
    retry_at_unix_seconds: i64,
    failed_attempts: i64,
    http_status: i64,
    status_message: String,
}

impl TryFrom<StoredBackoff> for Backoff {
    type Error = StoreError;

    fn try_from(stored: StoredBackoff) -> Result<Self, StoreError> {
        Ok(Self {
            retry_after_unix: stored.retry_at_unix_seconds,
            attempts: stored.failed_attempts.try_into()?,
            status: stored.http_status.try_into()?,
            message: match stored.status_message.as_str() {
                "" => StatusExplanation::Unexplained,
                _ => StatusExplanation::Stated(stored.status_message),
            },
        })
    }
}

pub async fn load(source: &'static str) -> Option<Backoff> {
    in_state_store(move |connection| read_backoff(connection, source))
        .await
        .unwrap_or_else(|error| {
            tracing::warn!("rate limit backoff: load failed for {source}: {error}");
            None
        })
}

pub async fn save(source: &'static str, backoff: &Backoff) {
    let backoff = backoff.clone();
    with_state_store(
        &format!("rate limit backoff: save failed for {source}"),
        move |connection| write_backoff(connection, source, &backoff),
    )
    .await;
}

pub async fn clear(source: &'static str) {
    with_state_store(
        &format!("rate limit backoff: clear failed for {source}"),
        move |connection| clear_backoff(connection, source),
    )
    .await;
}

fn read_backoff(
    connection: &mut SqliteConnection,
    source: &str,
) -> Result<Option<Backoff>, StoreError> {
    rate_limit_backoffs::table
        .find(source)
        .first::<StoredBackoff>(connection)
        .optional()?
        .map(Backoff::try_from)
        .transpose()
}

fn write_backoff(
    connection: &mut SqliteConnection,
    source: &str,
    backoff: &Backoff,
) -> Result<(), StoreError> {
    diesel::replace_into(rate_limit_backoffs::table)
        .values(StoredBackoff {
            api_source: source.to_owned(),
            retry_at_unix_seconds: backoff.retry_after_unix,
            failed_attempts: i64::from(backoff.attempts),
            http_status: i64::from(backoff.status),
            status_message: match &backoff.message {
                StatusExplanation::Stated(stated) => stated.clone(),
                StatusExplanation::Unexplained => String::new(),
            },
        })
        .execute(connection)?;
    Ok(())
}

fn clear_backoff(connection: &mut SqliteConnection, source: &str) -> Result<(), StoreError> {
    diesel::delete(rate_limit_backoffs::table)
        .filter(rate_limit_backoffs::api_source.eq(source))
        .execute(connection)?;
    Ok(())
}

#[must_use]
pub fn now_unix() -> i64 {
    let seconds_of = |span: Duration| {
        i64::try_from(span.as_secs()).expect("seconds since 1970 fit i64 for billions of years")
    };
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(since_epoch) => seconds_of(since_epoch),
        Err(before_epoch) => -seconds_of(before_epoch.duration()),
    }
}

#[cfg(test)]
mod tests {
    use super::{Backoff, read_backoff, write_backoff};
    use crate::{
        sqlite_state_store::migrated_in_memory_store,
        system_protocol_clients::http_json_client::StatusExplanation,
    };

    fn backoff() -> Backoff {
        Backoff {
            retry_after_unix: 1_700_000_000,
            attempts: 3,
            status: 429,
            message: StatusExplanation::Stated("slow down".to_owned()),
        }
    }

    #[test]
    fn backoff_survives_a_round_trip() {
        let mut connection = migrated_in_memory_store();
        write_backoff(&mut connection, "claude", &backoff()).unwrap();

        assert_eq!(
            read_backoff(&mut connection, "claude").unwrap(),
            Some(backoff())
        );
    }

    #[test]
    fn an_unexplained_backoff_replaces_an_explained_one() {
        let mut connection = migrated_in_memory_store();
        let unexplained = Backoff {
            message: StatusExplanation::Unexplained,
            ..backoff()
        };
        write_backoff(&mut connection, "claude", &backoff()).unwrap();
        write_backoff(&mut connection, "claude", &unexplained).unwrap();

        assert_eq!(
            read_backoff(&mut connection, "claude").unwrap(),
            Some(unexplained)
        );
    }
}
