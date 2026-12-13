use std::{path::PathBuf, time::Duration};

use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, SecondsFormat, Utc};
use futures::{Stream, StreamExt};
use rust_decimal::Decimal;
use serde::{Deserialize, Deserializer, de};
use serde_json::json;
use sottomano_toml_config::severity::Severity;

use crate::{
    PolledSource, Source,
    ai_usage_spend::{
        calendar_spend_forecast::{CalendarSpan, SpendBudget},
        model_spend_ranking::{ModelRanking, ModelSpend},
        spend_money::{Money, deserialize_usd, usd},
        token_quantities::TokenCount,
        usage_quota::Quota,
    },
    network_connectivity::internet_connectivity_gate,
    secret_file_reads::{AuthenticatedFetchError, read_secret},
    system_protocol_clients::{
        dbus_desktop_buses::{OnBus, SystemBus},
        http_json_client::{self, HttpJsonClient},
    },
};

const OPEN_ROUTER_STRICT_BUDGET_POLLING: Duration = Duration::from_secs(300);

const OPEN_ROUTER_SPEND_POLLING: Duration = Duration::from_mins(1);

const ANALYTICS_URL: &str = "https://openrouter.ai/api/v1/analytics/query";
const CREDITS_URL: &str = "https://openrouter.ai/api/v1/credits";
const KEYS_URL: &str = "https://openrouter.ai/api/v1/keys";
const ANALYTICS_HOUR_FORMAT: &str = "%Y-%m-%d %H:%M:%S";

#[derive(Deserialize)]
struct Envelope<T> {
    data: T,
}

#[derive(Deserialize)]
struct Analytics {
    data: Vec<Usage>,
}

#[derive(Deserialize)]
struct Usage {
    #[serde(rename = "date__hour", deserialize_with = "utc_hour")]
    hour: DateTime<Utc>,
    model: Option<String>,
    #[serde(rename = "total_usage", deserialize_with = "deserialize_usd")]
    cost: Money,
    #[serde(rename = "tokens_total")]
    tokens: TokenCount,
}

impl Usage {
    fn local_day(&self) -> NaiveDate {
        self.hour.with_timezone(&Local).date_naive()
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Credits {
    #[serde(rename = "total_credits", deserialize_with = "deserialize_usd")]
    pub total: Money,
    #[serde(rename = "total_usage", deserialize_with = "deserialize_usd")]
    pub used: Money,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpanSpend {
    pub span: CalendarSpan,
    pub models: ModelRanking,
}

impl SpanSpend {
    #[must_use]
    pub fn projected_cost(&self, now: DateTime<Local>) -> Option<Money> {
        self.span.projected_cost(&self.models.total(), now)
    }

    fn within(span: CalendarSpan, hourly: &[Usage]) -> Self {
        let models = hourly
            .iter()
            .filter(|usage| span.contains(usage.local_day()))
            .filter_map(|usage| {
                Some(ModelSpend {
                    model: short_model(usage.model.as_deref()?),
                    cost: usage.cost,
                    tokens: usage.tokens,
                })
            })
            .collect();
        Self { span, models }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OpenRouterAccount {
    pub management_key: PathBuf,
    pub budget: SpendBudget,
    pub daily_warning_usd: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpenRouterSpend {
    pub budget: SpendBudget,
    pub daily_warning_usd: u32,
    pub today: SpanSpend,
    pub week: SpanSpend,
    pub month: SpanSpend,
}

impl OpenRouterSpend {
    #[must_use]
    pub fn daily_warning(&self) -> Money {
        usd(Decimal::from(self.daily_warning_usd))
    }

    #[must_use]
    pub fn daily_severity(&self) -> Severity {
        if self.today.models.total().amount() >= self.daily_warning().amount() {
            Severity::Warning
        } else {
            Severity::Normal
        }
    }

    #[must_use]
    pub fn quotas(&self, now: DateTime<Utc>) -> Vec<Quota> {
        vec![self.month.span.budget_quota(
            "OpenRouter monthly budget",
            &self.month.models.total(),
            &self.budget,
            now.with_timezone(&Local),
        )]
    }
}

impl Source for OpenRouterSpend {
    type SourceError = AuthenticatedFetchError;
    type SourceInputs = OnBus<SystemBus, OpenRouterAccount>;

    const NAME: &'static str = "OpenRouter soft budget";

    fn gate(
        inputs: &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        internet_connectivity_gate::online_gate(inputs.bus.clone())
            .map(|access| access.map_err(Self::SourceError::from))
    }
}

impl PolledSource for OpenRouterSpend {
    const POLL_PERIOD: Duration = OPEN_ROUTER_SPEND_POLLING;

    type PollState = HttpJsonClient;

    async fn poll(
        inputs: &Self::SourceInputs,
        http_client: &mut HttpJsonClient,
    ) -> Result<Self, Self::SourceError> {
        Self::poll(http_client, inputs.inputs.clone()).await
    }
}

impl OpenRouterSpend {
    async fn poll(
        http_client: &HttpJsonClient,
        account: OpenRouterAccount,
    ) -> Result<Self, AuthenticatedFetchError> {
        let key = read_secret(&account.management_key)?;
        let today = Local::now().date_naive();
        let week = CalendarSpan::week_containing(today);
        let month = CalendarSpan::month_containing(today);
        let hourly = hourly_usage_since(
            http_client,
            &key,
            CalendarSpan::day(week.since.min(month.since)),
        )
        .await?;
        Ok(Self {
            today: SpanSpend::within(CalendarSpan::day(today), &hourly),
            week: SpanSpend::within(week, &hourly),
            month: SpanSpend::within(month, &hourly),
            budget: account.budget,
            daily_warning_usd: account.daily_warning_usd,
        })
    }
}

impl Credits {
    #[must_use]
    pub fn remaining(&self) -> Money {
        usd(self.total.amount() - self.used.amount())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LimitReset {
    Daily,
    Weekly,
    Monthly,
    #[serde(skip)]
    Never,
}

#[derive(Deserialize)]
struct ApiKey {
    name: String,
    disabled: bool,
    limit: Option<Decimal>,
    limit_remaining: Option<Decimal>,
    limit_reset: Option<LimitReset>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyLimit {
    pub name: String,
    pub limit: Money,
    pub remaining: Money,
    pub reset: LimitReset,
}

impl ApiKey {
    fn enforced_limit(self) -> Option<KeyLimit> {
        Some(KeyLimit {
            limit: usd(self.limit.filter(|_| !self.disabled)?),
            remaining: usd(self.limit_remaining?),
            reset: self.limit_reset.unwrap_or(LimitReset::Never),
            name: self.name,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpenRouterStrictBudget {
    pub credits: Credits,
    pub key_limits: Vec<KeyLimit>,
}

impl OpenRouterStrictBudget {
    #[must_use]
    pub fn tightest_remaining(&self) -> Money {
        self.key_limits.iter().map(|key| key.remaining).fold(
            self.credits.remaining(),
            |tightest, remaining| {
                if remaining.amount() < tightest.amount() {
                    remaining
                } else {
                    tightest
                }
            },
        )
    }

    #[must_use]
    pub fn credit_standing(&self) -> CreditStanding {
        if self.tightest_remaining().is_positive() {
            CreditStanding::Remaining
        } else {
            CreditStanding::Exhausted
        }
    }
}

impl Source for OpenRouterStrictBudget {
    type SourceError = AuthenticatedFetchError;
    type SourceInputs = OnBus<SystemBus, PathBuf>;

    const NAME: &'static str = "OpenRouter strict budget";

    fn gate(
        inputs: &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        internet_connectivity_gate::online_gate(inputs.bus.clone())
            .map(|access| access.map_err(Self::SourceError::from))
    }
}

impl PolledSource for OpenRouterStrictBudget {
    const POLL_PERIOD: Duration = OPEN_ROUTER_STRICT_BUDGET_POLLING;

    type PollState = HttpJsonClient;

    async fn poll(
        inputs: &Self::SourceInputs,
        http_client: &mut HttpJsonClient,
    ) -> Result<Self, Self::SourceError> {
        Self::poll(http_client, inputs.inputs.clone()).await
    }
}

impl OpenRouterStrictBudget {
    async fn poll(
        http_client: &HttpJsonClient,
        key: PathBuf,
    ) -> Result<Self, AuthenticatedFetchError> {
        let key = read_secret(&key)?;
        Ok(Self {
            credits: credits(http_client, &key).await?,
            key_limits: key_limits(http_client, &key).await?,
        })
    }
}

async fn hourly_usage_since(
    http_client: &HttpJsonClient,
    key: &str,
    first_day: CalendarSpan,
) -> Result<Vec<Usage>, AuthenticatedFetchError> {
    let start = first_day.starts_at();
    let payload = json!({
        "metrics": ["total_usage", "tokens_total"],
        "dimensions": ["model"],
        "granularity": "hour",
        "time_range": { "start": rfc3339(start), "end": rfc3339(Utc::now()) },
        "limit": 10000,
    });
    let auth = format!("Bearer {key}");
    let resp = http_client
        .post_json(ANALYTICS_URL, &[("Authorization", &auth)], &payload)
        .await?;
    if resp.status != 200 {
        return Err(http_json_client::Error::status(resp.status, resp.body).into());
    }
    let analytics: Envelope<Analytics> = http_json_client::decode(resp.body)?;
    Ok(analytics.data.data)
}

fn utc_hour<'de, D: Deserializer<'de>>(deserializer: D) -> Result<DateTime<Utc>, D::Error> {
    let text = String::deserialize(deserializer)?;
    NaiveDateTime::parse_from_str(&text, ANALYTICS_HOUR_FORMAT)
        .map(|hour| hour.and_utc())
        .map_err(de::Error::custom)
}

async fn credits(
    http_client: &HttpJsonClient,
    key: &str,
) -> Result<Credits, AuthenticatedFetchError> {
    let auth = format!("Bearer {key}");
    let envelope: Envelope<Credits> = http_client
        .get_json(CREDITS_URL, &[("Authorization", &auth)])
        .await?;
    Ok(envelope.data)
}

async fn key_limits(
    http_client: &HttpJsonClient,
    key: &str,
) -> Result<Vec<KeyLimit>, AuthenticatedFetchError> {
    let auth = format!("Bearer {key}");
    let envelope: Envelope<Vec<ApiKey>> = http_client
        .get_json(KEYS_URL, &[("Authorization", &auth)])
        .await?;
    Ok(envelope
        .data
        .into_iter()
        .filter_map(ApiKey::enforced_limit)
        .collect())
}

fn rfc3339(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn short_model(slug: &str) -> String {
    let base = slug.rsplit_once('/').map_or(slug, |(_, base)| base);
    match base.rsplit_once('-') {
        Some((head, tail))
            if tail.len() == 8 && tail.bytes().all(|tail_byte| tail_byte.is_ascii_digit()) =>
        {
            head.to_owned()
        }
        _ => base.to_owned(),
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreditStanding {
    Remaining,
    Exhausted,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpenRouterSpendToday {
    pub spend: SpanSpend,
    pub daily_warning: Money,
    pub daily_severity: Severity,
}

impl From<&OpenRouterSpend> for OpenRouterSpendToday {
    fn from(spend: &OpenRouterSpend) -> Self {
        OpenRouterSpendToday {
            spend: spend.today.clone(),
            daily_warning: spend.daily_warning(),
            daily_severity: spend.daily_severity(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpenRouterSpendThisWeek {
    pub spend: SpanSpend,
}

impl From<&OpenRouterSpend> for OpenRouterSpendThisWeek {
    fn from(spend: &OpenRouterSpend) -> Self {
        OpenRouterSpendThisWeek {
            spend: spend.week.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpenRouterSpendThisMonth {
    pub spend: SpanSpend,
    pub budget: SpendBudget,
}

impl From<&OpenRouterSpend> for OpenRouterSpendThisMonth {
    fn from(spend: &OpenRouterSpend) -> Self {
        OpenRouterSpendThisMonth {
            spend: spend.month.clone(),
            budget: spend.budget.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpenRouterKeyLimits {
    pub key_limits: Vec<KeyLimit>,
}

impl From<&OpenRouterStrictBudget> for OpenRouterKeyLimits {
    fn from(budget: &OpenRouterStrictBudget) -> Self {
        OpenRouterKeyLimits {
            key_limits: budget.key_limits.clone(),
        }
    }
}
