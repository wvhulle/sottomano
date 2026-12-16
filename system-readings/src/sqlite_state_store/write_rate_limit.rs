use std::time::{Duration, SystemTime, UNIX_EPOCH};

use diesel::{
    ExpressionMethods, Insertable, OptionalExtension, QueryDsl, Queryable, RunQueryDsl,
    SqliteConnection,
};

use crate::{
    sqlite_state_store::{
        StoreError, in_state_store, table_schema::rate_limit_waits, with_state_store,
    },
    system_protocol_clients::http_json_client::StatusExplanation,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateLimitWait {
    pub retry_after_unix: i64,
    pub status: u16,
    pub message: StatusExplanation,
}

impl RateLimitWait {
    #[must_use]
    pub fn remaining(&self) -> Option<Duration> {
        let seconds = self.retry_after_unix.checked_sub(now_unix())?;
        (seconds > 0).then(|| Duration::from_secs(seconds.unsigned_abs()))
    }
}

#[derive(Queryable, Insertable)]
#[diesel(table_name = rate_limit_waits)]
struct StoredRateLimitWait {
    api_source: String,
    retry_at_unix_seconds: i64,
    http_status: i32,
    status_message: String,
}

impl TryFrom<StoredRateLimitWait> for RateLimitWait {
    type Error = StoreError;

    fn try_from(stored: StoredRateLimitWait) -> Result<Self, StoreError> {
        Ok(Self {
            retry_after_unix: stored.retry_at_unix_seconds,
            status: stored.http_status.try_into()?,
            message: match stored.status_message.as_str() {
                "" => StatusExplanation::Unexplained,
                _ => StatusExplanation::Stated(stored.status_message),
            },
        })
    }
}

pub async fn load(source: &'static str) -> Option<RateLimitWait> {
    in_state_store(move |connection| read_rate_limit_wait(connection, source))
        .await
        .unwrap_or_else(|error| {
            tracing::warn!("rate limit wait: load failed for {source}: {error}");
            None
        })
}

pub async fn save(source: &'static str, wait: &RateLimitWait) {
    let wait = wait.clone();
    with_state_store(
        &format!("rate limit wait: save failed for {source}"),
        move |connection| write_rate_limit_wait(connection, source, &wait),
    )
    .await;
}

pub async fn clear(source: &'static str) {
    with_state_store(
        &format!("rate limit wait: clear failed for {source}"),
        move |connection| clear_rate_limit_wait(connection, source),
    )
    .await;
}

fn read_rate_limit_wait(
    connection: &mut SqliteConnection,
    source: &str,
) -> Result<Option<RateLimitWait>, StoreError> {
    rate_limit_waits::table
        .find(source)
        .first::<StoredRateLimitWait>(connection)
        .optional()?
        .map(RateLimitWait::try_from)
        .transpose()
}

fn write_rate_limit_wait(
    connection: &mut SqliteConnection,
    source: &str,
    wait: &RateLimitWait,
) -> Result<(), StoreError> {
    diesel::replace_into(rate_limit_waits::table)
        .values(StoredRateLimitWait {
            api_source: source.to_owned(),
            retry_at_unix_seconds: wait.retry_after_unix,
            http_status: i32::from(wait.status),
            status_message: match &wait.message {
                StatusExplanation::Stated(stated) => stated.clone(),
                StatusExplanation::Unexplained => String::new(),
            },
        })
        .execute(connection)?;
    Ok(())
}

fn clear_rate_limit_wait(
    connection: &mut SqliteConnection,
    source: &str,
) -> Result<(), StoreError> {
    diesel::delete(rate_limit_waits::table)
        .filter(rate_limit_waits::api_source.eq(source))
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
