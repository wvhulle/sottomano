use crate::{
    SourcePresence,
    delivery_cadence_drivers::ChangeWatchFailure,
    system_protocol_clients::{dbus_desktop_buses::SystemBus, shell_command_output},
};
mod ccusage_monthly_usage;
mod free_quota;
mod metered_quota;

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use futures::{Stream, StreamExt, TryStreamExt, stream};
use serde::Deserialize;

pub use self::{
    ccusage_monthly_usage::CopilotCcusage, free_quota::CopilotFree, metered_quota::CopilotMetered,
};
use crate::{
    SnapshotFetch, SnapshotSource,
    ai_usage_spend::{ccusage_cli_reports, subscription_plan::SubscriptionPlan},
    backing_service_availability::{Availability, AvailabilityStreams},
    delivery_cadence_drivers::PeriodicPolling,
    network_connectivity::internet_connectivity_gate,
    secret_file_reads::{SecretUnreadable, read_secret},
    system_protocol_clients::{
        dbus_desktop_buses::OnBus,
        http_json_client::{self, HttpJsonClient},
        inotify_file_presence::path_present,
    },
};

const API_BASE: &str = "https://api.github.com";
pub const USER_ENDPOINT: &str = "/copilot_internal/user";
const USER_AGENT: &str = "sottomano";
pub(super) const USER_POLLING: PeriodicPolling = PeriodicPolling::every(Duration::from_secs(15));

#[derive(Debug, Clone, thiserror::Error)]
pub enum Error {
    #[error("transcript watch: {0}")]
    ChangeWatch(#[from] ChangeWatchFailure),
    #[error("GitHub token: {0}")]
    Secret(#[from] SecretUnreadable),
    #[error("{0}")]
    Fetch(#[from] http_json_client::Error),
    #[error("no metered quota in response")]
    NoQuota,
    #[error("the signed-in GitHub account is on another Copilot plan")]
    OtherPlan,
    #[error("ccusage: {0}")]
    Ccusage(#[from] ccusage_cli_reports::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CopilotPlan {
    Free,
    Metered,
}

impl UserInfo {
    fn plan_kind(&self) -> CopilotPlan {
        match self.limited_user_quotas {
            Some(_) => CopilotPlan::Free,
            None => CopilotPlan::Metered,
        }
    }
}

#[derive(Deserialize)]
struct UserInfo {
    limited_user_quotas: Option<FreeQuotas>,
    quota_snapshots: Option<QuotaSnapshots>,
    copilot_plan: Option<String>,
    access_type_sku: Option<String>,
    limited_user_reset_date: Option<i64>,
    quota_reset_date_utc: Option<String>,
    quota_reset_date: Option<String>,
}

#[derive(Deserialize)]
struct FreeQuotas {
    chat: i64,
    completions: i64,
}

#[derive(Deserialize)]
struct QuotaSnapshots {
    premium_interactions: Option<QuotaSnapshot>,
    chat: Option<QuotaSnapshot>,
}

#[derive(Deserialize)]
struct QuotaSnapshot {
    has_quota: bool,
    entitlement: i64,
    quota_remaining: f64,
    percent_remaining: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuotaReset {
    At(DateTime<Utc>),
    Unannounced,
}

impl UserInfo {
    fn plan(&self) -> SubscriptionPlan {
        [&self.access_type_sku, &self.copilot_plan]
            .into_iter()
            .flatten()
            .find(|plan| !plan.is_empty())
            .map_or(SubscriptionPlan::Unnamed, |plan| {
                SubscriptionPlan::Named(plan.clone())
            })
    }
}

fn plan_polls<S, F>(
    account: OnBus<SystemBus, PathBuf>,
    wanted_plan: CopilotPlan,
    poll: impl Fn(HttpJsonClient, OnBus<SystemBus, PathBuf>) -> F + Send + Sync + Clone + 'static,
) -> impl Stream<Item = SnapshotFetch<S>> + Send
where
    S: SnapshotSource<StreamInputs = OnBus<SystemBus, PathBuf>, Error = Error> + PartialEq,
    F: Future<Output = Result<S, Error>> + Send + 'static,
{
    let http_client = HttpJsonClient::default();
    let missing_credentials = account.inputs.clone();
    path_present(account.inputs.clone()).while_available(
        move || {
            let account = account.clone();
            let poll = poll.clone();
            let http_client = http_client.clone();
            internet_connectivity_gate::while_online(account.bus.clone(), move || {
                let checked = account.inputs.clone();
                let polled = account.clone();
                let poll = poll.clone();
                let checking_client = http_client.clone();
                let http_client = http_client.clone();
                stream::once(async move { user_info(&checking_client, &checked).await })
                    .map_ok(move |info| {
                        let plan_availability = if info.plan_kind() == wanted_plan {
                            Availability::Available
                        } else {
                            Availability::Unavailable
                        };
                        let polled = polled.clone();
                        let poll = poll.clone();
                        let http_client = http_client.clone();
                        stream::iter([plan_availability])
                            .while_available(
                                move || {
                                    let polled = polled.clone();
                                    let poll = poll.clone();
                                    let http_client = http_client.clone();
                                    USER_POLLING.poll_deliveries(move || {
                                        let http_client = http_client.clone();
                                        let polled = polled.clone();
                                        let poll = poll.clone();
                                        async move { poll(http_client, polled).await }
                                    })
                                },
                                || Err(Error::OtherPlan),
                            )
                            .map(Ok)
                    })
                    .try_flatten()
                    .map(|delivery| delivery.unwrap_or_else(|failure| Err(failure)))
            })
        },
        move || {
            Err(Error::Secret(SecretUnreadable::Missing {
                path: missing_credentials.clone(),
            }))
        },
    )
}

async fn user_info(http_client: &HttpJsonClient, key: &Path) -> Result<UserInfo, Error> {
    let token = read_secret(key)?;
    let auth = format!("token {token}");
    Ok(http_client
        .get_json(
            &format!("{API_BASE}{USER_ENDPOINT}"),
            &[
                ("Authorization", &auth),
                ("Accept", "application/json"),
                ("User-Agent", USER_AGENT),
            ],
        )
        .await?)
}

fn quota_reset(info: &UserInfo) -> QuotaReset {
    quota_reset_instant(info).map_or(QuotaReset::Unannounced, QuotaReset::At)
}

fn quota_reset_instant(info: &UserInfo) -> Option<DateTime<Utc>> {
    let instant = info.quota_reset_date_utc.as_deref().and_then(|reset_text| {
        reset_text
            .parse()
            .inspect_err(|parse_failure| {
                tracing::warn!(
                    "copilot usage: invalid quota reset instant {reset_text:?}: {parse_failure}"
                );
            })
            .ok()
    });
    instant.or_else(|| {
        let reset_text = info.quota_reset_date.as_deref()?;
        let date: NaiveDate = reset_text
            .parse()
            .inspect_err(|parse_failure| {
                tracing::warn!(
                    "copilot usage: invalid quota reset date {reset_text:?}: {parse_failure}"
                );
            })
            .ok()?;
        Some(date.and_time(NaiveTime::MIN).and_utc())
    })
}

impl From<Error> for SourcePresence {
    fn from(failure: Error) -> Self {
        match failure {
            Error::OtherPlan
            | Error::Secret(SecretUnreadable::Missing { .. })
            | Error::Ccusage(ccusage_cli_reports::Error::Command(
                shell_command_output::Error::NotInstalled { .. },
            )) => SourcePresence::Absent,
            _ => SourcePresence::Present,
        }
    }
}
