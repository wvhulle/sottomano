use std::future::ready;

use sottomano_app_integration::finished_commands::{self};

use crate::{
    SourcePresence,
    network_connectivity::internet_connectivity_gate::InternetUnreachable,
    source_loops::{ChangeWatchFailure, nested_gate},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
mod ccusage_billing_blocks;
mod ccusage_model_ranking;
mod enterprise_spend;
mod oauth_rate_limit_wait;
mod oauth_usage_api;
mod usage_windows;
mod weekly_model_windows;

use std::{
    fmt::{Display, Formatter, Result as FmtResult},
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use futures::{Stream, StreamExt, stream};
use serde::Deserialize;
use sottomano_toml_config::secrets::StoredSecret;

pub use self::{
    ccusage_billing_blocks::{
        ClaudeCcusageBlock, ClaudeCcusageBlockSource, ClaudeCcusagePeriods,
        ClaudeCcusagePeriodsSource, ClaudeLocalLogs, ClaudeSpendThisMonth, ClaudeSpendThisWeek,
        ClaudeSpendToday,
    },
    ccusage_model_ranking::{ClaudeCcusageModels, ClaudeCcusageModelsSource},
    enterprise_spend::{
        ClaudeEnterpriseSpend, ClaudeEnterpriseSpendSource, ClaudeOrganization,
        ClaudeOrganizationSource, SpendLimit,
    },
    usage_windows::{
        ClaudeExtraUsage, ClaudeSessionWindow, ClaudeUsageWindows, ClaudeUsageWindowsSource,
        ClaudeWeeklyWindow, ExtraAllowance, ExtraSpend, ExtraStatus, ExtraUsage, ExtraUsageOffer,
        WindowUsage,
    },
    weekly_model_windows::WeeklyModelWindow,
};
use crate::{
    ai_usage_spend::{ccusage_cli_reports, subscription_plan::SubscriptionPlan},
    backing_service_availability::{Availability, AvailabilityStreams},
    network_connectivity::internet_connectivity_gate,
    system_protocol_clients::{
        http_json_client::{self},
        inotify_file_presence::path_present,
    },
};

const SUBSCRIPTION_SCOPE: &str = "user:inference";
const ENTERPRISE_SUBSCRIPTION: &str = "enterprise";

#[derive(Debug, Clone)]
pub enum Error {
    NoMatchingLogin,
    ChangeWatch(ChangeWatchFailure),
    Credentials,
    NoToken,
    RateLimited(http_json_client::Error),
    RateLimitWaiting {
        remaining: Duration,
        cause: http_json_client::Error,
    },
    Fetch(http_json_client::Error),
    Ccusage(ccusage_cli_reports::Error),
    UnknownCurrency(String),
    Offline(InternetUnreachable),
}

impl Display for Error {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self {
            Error::NoMatchingLogin => write!(formatter, "no Claude login of this kind"),
            Error::ChangeWatch(watch_failure) => {
                write!(formatter, "transcript watch: {watch_failure}")
            }
            Error::Credentials => write!(formatter, "credentials file unreadable"),
            Error::NoToken => write!(formatter, "no OAuth token in credentials"),
            Error::RateLimited(cause) => write!(formatter, "rate limited: {cause}"),
            Error::RateLimitWaiting { remaining, cause } => write!(
                formatter,
                "rate limited: {cause}, retrying in {} s",
                remaining.as_secs()
            ),
            Error::Fetch(error) => write!(formatter, "{error}"),
            Error::Ccusage(error) => write!(formatter, "ccusage: {error}"),
            Error::UnknownCurrency(code) => write!(formatter, "unknown currency {code:?}"),
            Error::Offline(reason) => write!(formatter, "{reason}"),
        }
    }
}

impl From<InternetUnreachable> for Error {
    fn from(reason: InternetUnreachable) -> Self {
        Error::Offline(reason)
    }
}

impl From<ChangeWatchFailure> for Error {
    fn from(watch_failure: ChangeWatchFailure) -> Self {
        Error::ChangeWatch(watch_failure)
    }
}

impl From<http_json_client::Error> for Error {
    fn from(error: http_json_client::Error) -> Self {
        Error::Fetch(error)
    }
}

impl From<ccusage_cli_reports::Error> for Error {
    fn from(error: ccusage_cli_reports::Error) -> Self {
        Error::Ccusage(error)
    }
}

#[derive(Deserialize)]
struct Credentials {
    #[serde(rename = "claudeAiOauth")]
    oauth: Option<Oauth>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Oauth {
    access_token: Option<String>,
    rate_limit_tier: Option<String>,
    subscription_type: Option<String>,
    #[serde(default)]
    scopes: Vec<String>,
}

fn read_credentials(path: &Path) -> Result<Credentials, Error> {
    let raw = fs::read_to_string(path).map_err(|_| Error::Credentials)?;
    serde_json::from_str(&raw).map_err(|_| Error::Credentials)
}

fn subscription_login(path: &Path) -> Option<Oauth> {
    read_credentials(path)
        .inspect_err(|credentials_failure| {
            tracing::debug!(path = %path.display(), error = %credentials_failure, "claude usage: no login");
        })
        .ok()?
        .oauth
        .filter(|oauth| {
            oauth.access_token.is_some()
                && oauth.scopes.iter().any(|scope| scope == SUBSCRIPTION_SCOPE)
        })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginKind {
    Subscription,
    Enterprise,
    LoggedOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubscriptionCoverage {
    Covered,
    Uncovered,
}

impl From<LoginKind> for SubscriptionCoverage {
    fn from(login_kind: LoginKind) -> Self {
        match login_kind {
            LoginKind::Subscription => SubscriptionCoverage::Covered,
            LoginKind::Enterprise | LoginKind::LoggedOut => SubscriptionCoverage::Uncovered,
        }
    }
}

fn login_kind(path: &Path) -> LoginKind {
    match subscription_login(path) {
        Some(oauth) => match oauth.subscription_type.as_deref() {
            Some(ENTERPRISE_SUBSCRIPTION) => LoginKind::Enterprise,
            _ => LoginKind::Subscription,
        },
        None => LoginKind::LoggedOut,
    }
}

fn logins(credentials: PathBuf) -> impl Stream<Item = LoginKind> + Send {
    path_present(credentials.clone()).map(move |_| login_kind(&credentials))
}

fn credential_paths(credentials: &StoredSecret) -> Vec<PathBuf> {
    match credentials {
        StoredSecret::Present(credentials_path) => vec![credentials_path.clone()],
        StoredSecret::Absent => Vec::new(),
    }
}

fn logged_out_kinds(credentials: &StoredSecret) -> Vec<LoginKind> {
    match credentials {
        StoredSecret::Present(_) => Vec::new(),
        StoredSecret::Absent => vec![LoginKind::LoggedOut],
    }
}

pub(super) fn login_online_gate(
    system_bus: &SystemBus,
    key_file: &Path,
    wanted: LoginKind,
) -> impl Stream<Item = Result<(), Error>> + Send + 'static + use<> {
    let system_bus = system_bus.clone();
    nested_gate(
        logins(key_file.to_path_buf()).map(move |kind| {
            if kind == wanted {
                Ok(())
            } else {
                Err(Error::NoMatchingLogin)
            }
        }),
        move || {
            internet_connectivity_gate::online_gate(system_bus.clone())
                .map(|access| access.map_err(Error::from))
        },
    )
}

fn local_log_samples<Sample, Failure, R>(
    logs: ClaudeLocalLogs,
    wanted_coverage: SubscriptionCoverage,
    samples: impl Fn(ClaudeLocalLogs) -> R + Send + Clone + 'static,
) -> impl Stream<Item = Result<Sample, Failure>> + Send
where
    Sample: PartialEq + Send + 'static,
    Failure: From<Error> + Send + 'static,
    R: Stream<Item = Result<Sample, Failure>> + Send,
{
    stream::once(ready(ccusage_cli_reports::ccusage_availability())).while_available(
        move || {
            let coverage_availability = move |kind: LoginKind| {
                if SubscriptionCoverage::from(kind) == wanted_coverage {
                    Availability::Available
                } else {
                    Availability::Unavailable
                }
            };
            let login_matches = stream::iter(logged_out_kinds(&logs.credentials))
                .chain(stream::iter(credential_paths(&logs.credentials)).flat_map(logins))
                .map(coverage_availability);
            let logs = logs.clone();
            let samples = samples.clone();
            login_matches.while_available(
                move || samples(logs.clone()),
                || Err(Error::NoMatchingLogin.into()),
            )
        },
        || {
            Err(Error::Ccusage(ccusage_cli_reports::Error::Command(
                finished_commands::Error::NotInstalled {
                    program: ccusage_cli_reports::PROGRAM.to_owned(),
                },
            ))
            .into())
        },
    )
}

fn plan(oauth: &Oauth) -> SubscriptionPlan {
    plan_name(oauth).map_or(SubscriptionPlan::Unnamed, SubscriptionPlan::Named)
}

fn plan_name(oauth: &Oauth) -> Option<String> {
    let subscription = oauth
        .subscription_type
        .as_deref()
        .filter(|value| !value.is_empty());
    let tier = oauth
        .rate_limit_tier
        .as_deref()
        .map(|tier| tier.trim_start_matches("default_claude_"))
        .filter(|tier| !tier.is_empty());
    let name = match subscription {
        Some(subscription) => tier
            .filter(|tier| tier.starts_with(subscription))
            .unwrap_or(subscription),
        None => tier?,
    };
    Some(title_case(&name.replace('_', " ")))
}

fn title_case(text: &str) -> String {
    text.split_whitespace()
        .map(|word| {
            word.chars()
                .take(1)
                .flat_map(char::to_uppercase)
                .chain(word.chars().skip(1))
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

impl From<Error> for SourcePresence {
    fn from(failure: Error) -> Self {
        match failure {
            Error::NoMatchingLogin
            | Error::Ccusage(ccusage_cli_reports::Error::Command(
                finished_commands::Error::NotInstalled { .. },
            )) => SourcePresence::Absent,
            _ => SourcePresence::Present,
        }
    }
}
