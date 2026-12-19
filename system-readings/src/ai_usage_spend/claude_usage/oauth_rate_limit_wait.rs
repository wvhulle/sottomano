use std::time::Duration;

use sottomano_toml_config::friendly_duration::friendly_duration_text;

use super::Error;
use crate::{
    sqlite_state_store::write_rate_limit::{self, RateLimitWait},
    system_protocol_clients::http_json_client,
};

const SOURCE: &str = "claude-usage-oauth";
const RATE_LIMITED_STATUS: u16 = 429;

pub async fn still_waiting() -> Option<Error> {
    let stored = write_rate_limit::load(SOURCE).await?;
    let Some(remaining) = stored.remaining() else {
        tracing::info!("claude usage: rate limit wait over, resuming polling");
        write_rate_limit::clear(SOURCE).await;
        return None;
    };
    tracing::debug!(
        remaining = %friendly_duration_text(remaining),
        "claude usage: still waiting out the rate limit"
    );
    Some(Error::RateLimitWaiting {
        remaining,
        cause: http_json_client::Error::Status {
            status: stored.status,
            message: stored.message,
        },
    })
}

pub async fn record_rate_limit(resp: http_json_client::Response) -> Error {
    let server_wait_seconds = wait_seconds_from_headers(&resp);
    let message = http_json_client::failure_message(resp.body);
    match server_wait_seconds {
        Some(wait_seconds) => {
            tracing::warn!(
                message = ?message,
                wait = %friendly_duration_text(Duration::from_secs(wait_seconds.unsigned_abs())),
                "claude usage: rate limited, waiting as the server asks"
            );
            write_rate_limit::save(
                SOURCE,
                &RateLimitWait {
                    retry_after_unix: write_rate_limit::now_unix() + wait_seconds,
                    status: RATE_LIMITED_STATUS,
                    message: message.clone(),
                },
            )
            .await;
        }
        None => {
            tracing::warn!(
                message = ?message,
                "claude usage: rate limited without a server wait, retrying on the next poll"
            );
        }
    }
    Error::RateLimited(http_json_client::Error::Status {
        status: RATE_LIMITED_STATUS,
        message,
    })
}

pub async fn reset() {
    write_rate_limit::clear(SOURCE).await;
}

fn wait_seconds_from_headers(resp: &http_json_client::Response) -> Option<i64> {
    let seconds = resp
        .header("retry-after")
        .and_then(seconds_from_header)
        .or_else(|| {
            resp.header("anthropic-ratelimit-unified-reset")
                .and_then(seconds_from_header)
                .map(|reset| reset - write_rate_limit::now_unix())
        })?;
    if seconds > 0 {
        Some(seconds)
    } else {
        tracing::debug!(seconds, "claude usage: rate limit reset lies in the past");
        None
    }
}

fn seconds_from_header(header_text: &str) -> Option<i64> {
    header_text
        .trim()
        .parse()
        .inspect_err(|parse_failure| {
            tracing::warn!(
                header = header_text,
                error = %parse_failure,
                "claude usage: invalid rate limit header"
            );
        })
        .ok()
}
