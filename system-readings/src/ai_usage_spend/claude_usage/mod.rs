use crate::{
    SourcePresence,
    delivery_cadence_drivers::ChangeWatchFailure,
    system_protocol_clients::{dbus_desktop_buses::SystemBus, shell_command_output},
};
mod ccusage_billing_blocks;
mod ccusage_model_ranking;
mod enterprise_spend;
mod oauth_retry_backoff;
mod oauth_usage_api;
mod usage_windows;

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
        ClaudeCcusageBlock, ClaudeCcusagePeriods, ClaudeLocalLogs, ClaudeSpendThisMonth,
        ClaudeSpendThisWeek, ClaudeSpendToday,
    },
    ccusage_model_ranking::ClaudeCcusageModels,
    enterprise_spend::{ClaudeEnterpriseSpend, ClaudeOrganization, SpendLimit},
    usage_windows::{
        ClaudeExtraUsage, ClaudeSessionWindow, ClaudeSonnetWindow, ClaudeUsageWindows,
        ClaudeWeeklyWindow, ExtraAllowance, ExtraSpend, ExtraStatus, ExtraUsage, ExtraUsageOffer,
        SonnetWindow, WindowUsage,
    },
};
use crate::{
    SnapshotFetch, SnapshotSource,
    ai_usage_spend::{ccusage_cli_reports, subscription_plan::SubscriptionPlan},
    backing_service_availability::{Availability, AvailabilityStreams},
    delivery_cadence_drivers::PeriodicPolling,
    network_connectivity::internet_connectivity_gate,
    system_protocol_clients::{
        dbus_desktop_buses::OnBus,
        http_json_client::{self, HttpJsonClient},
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
    Backoff {
        remaining: Duration,
        cause: http_json_client::Error,
    },
    Fetch(http_json_client::Error),
    Ccusage(ccusage_cli_reports::Error),
    UnknownCurrency(String),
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
            Error::Backoff { remaining, cause } => write!(
                formatter,
                "rate limited: {cause}, retrying in {} s",
                remaining.as_secs()
            ),
            Error::Fetch(error) => write!(formatter, "{error}"),
            Error::Ccusage(error) => write!(formatter, "ccusage: {error}"),
            Error::UnknownCurrency(code) => write!(formatter, "unknown currency {code:?}"),
        }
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
            tracing::debug!(
                "claude usage: no login from {}: {credentials_failure}",
                path.display()
            );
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

fn login_polls<S, F>(
    polling: PeriodicPolling,
    OnBus {
        bus: system_bus,
        inputs: credentials,
    }: OnBus<SystemBus, PathBuf>,
    wanted: LoginKind,
    poll: impl Fn(HttpJsonClient, PathBuf) -> F + Send + Clone + 'static,
) -> impl Stream<Item = SnapshotFetch<S>> + Send
where
    S: SnapshotSource + PartialEq,
    S::Error: From<http_json_client::Error> + From<Error>,
    F: Future<Output = Result<S, S::Error>> + Send + 'static,
{
    let http_client = HttpJsonClient::default();
    logins(credentials.clone())
        .map(move |kind| {
            if kind == wanted {
                Availability::Available
            } else {
                Availability::Unavailable
            }
        })
        .while_available(
            move || {
                let credentials = credentials.clone();
                let poll = poll.clone();
                let http_client = http_client.clone();
                internet_connectivity_gate::while_online(system_bus.clone(), move || {
                    let credentials = credentials.clone();
                    let poll = poll.clone();
                    let http_client = http_client.clone();
                    polling.poll_deliveries(move || {
                        let credentials = credentials.clone();
                        let poll = poll.clone();
                        let http_client = http_client.clone();
                        async move { poll(http_client, credentials).await }
                    })
                })
            },
            || Err(Error::NoMatchingLogin.into()),
        )
}

fn local_log_samples<S, R>(
    logs: ClaudeLocalLogs,
    wanted_coverage: SubscriptionCoverage,
    samples: impl Fn(ClaudeLocalLogs) -> R + Send + Clone + 'static,
) -> impl Stream<Item = SnapshotFetch<S>> + Send
where
    S: SnapshotSource<StreamInputs = ClaudeLocalLogs> + PartialEq,
    S::Error: From<Error>,
    R: Stream<Item = SnapshotFetch<S>> + Send,
{
    stream::once(ccusage_cli_reports::ccusage_availability()).while_available(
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
                shell_command_output::Error::NotInstalled {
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
                shell_command_output::Error::NotInstalled { .. },
            )) => SourcePresence::Absent,
            _ => SourcePresence::Present,
        }
    }
}
