use crate::{
    SourcePresence,
    network_connectivity::internet_connectivity_gate::InternetUnreachable,
    source_loops::{ChangeWatchFailure, nested_gate},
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
use futures::{Stream, StreamExt, stream};
use serde::Deserialize;

pub use self::{
    ccusage_monthly_usage::CopilotCcusage, free_quota::CopilotFree, metered_quota::CopilotMetered,
};
use crate::{
    ai_usage_spend::{ccusage_cli_reports, subscription_plan::SubscriptionPlan},
    backing_service_availability::Availability,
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
pub(super) const USER_POLLING: Duration = Duration::from_secs(15);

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
    #[error("{0}")]
    Offline(#[from] InternetUnreachable),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CopilotPlan {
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

pub(super) fn plan_online_gate(
    account: &OnBus<SystemBus, PathBuf>,
    wanted_plan: CopilotPlan,
) -> impl Stream<Item = Result<(), Error>> + Send + 'static + use<> {
    let system_bus = account.bus.clone();
    let credentials = account.inputs.clone();
    let missing_credentials = account.inputs.clone();
    let credentials_gate =
        path_present(account.inputs.clone()).map(move |availability| match availability {
            Availability::Available => Ok(()),
            Availability::Unavailable => Err(Error::Secret(SecretUnreadable::Missing {
                path: missing_credentials.clone(),
            })),
        });
    nested_gate(credentials_gate, move || {
        let credentials = credentials.clone();
        nested_gate(
            internet_connectivity_gate::online_gate(system_bus.clone())
                .map(|access| access.map_err(Error::from)),
            move || {
                let credentials = credentials.clone();
                stream::once(async move {
                    let info = user_info(&HttpJsonClient::default(), &credentials).await?;
                    if info.plan_kind() == wanted_plan {
                        Ok(())
                    } else {
                        Err(Error::OtherPlan)
                    }
                })
            },
        )
    })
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
