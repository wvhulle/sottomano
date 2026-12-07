use std::{path::PathBuf, str::FromStr, time::Duration};

use futures::{Stream, try_join};
use rust_decimal::Decimal;
use serde::{Deserialize, Deserializer, de};

use crate::{
    SnapshotFetch, SnapshotSource,
    ai_usage_spend::spend_money::{Money, usd},
    delivery_cadence_drivers::{DeliveryCadence, PeriodicPolling},
    network_connectivity::internet_connectivity_gate,
    secret_file_reads::{AuthenticatedFetchError, read_secret},
    system_protocol_clients::{
        dbus_desktop_buses::{OnBus, SystemBus},
        http_json_client::HttpJsonClient,
    },
};

const OPEN_ROUTER_MODEL_RANKINGS_POLLING: PeriodicPolling =
    PeriodicPolling::every(Duration::from_hours(6));

const OPENROUTER_MODELS_URL: &str = "https://openrouter.ai/api/v1/models";
const OPENROUTER_BENCHMARKS_URL: &str = "https://openrouter.ai/api/v1/benchmarks?source=artificial-analysis&task_type=intelligence&max_results=100";
const OPENROUTER_SITE_URL: &str = "https://openrouter.ai";
const TOOL_CALLING_PARAMETER: &str = "tools";
const AGENTIC_MINIMUM_CONTEXT_TOKENS: u64 = 131_072;
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ModelRankingInputs {
    pub management_key: PathBuf,
    pub max_blended_per_million: Decimal,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoredModel {
    pub model: String,
    pub intelligence_index: f64,
    pub input_per_million: Money,
    pub output_per_million: Money,
    pub context_tokens: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpenRouterModelRankings {
    pub max_blended_per_million: Money,
    pub best_first: Vec<ScoredModel>,
    pub unscored_count: usize,
}

#[derive(Deserialize)]
struct ModelListing<T> {
    data: Vec<T>,
}

#[derive(Deserialize)]
struct OpenRouterModel {
    id: String,
    #[serde(default)]
    canonical_slug: String,
    #[serde(default)]
    context_length: u64,
    pricing: TokenPricing,
    #[serde(
        default,
        rename = "supported_parameters",
        deserialize_with = "lists_tool_calling"
    )]
    tool_calling: bool,
}

#[derive(Deserialize)]
struct TokenPricing {
    #[serde(rename = "prompt", deserialize_with = "usd_per_million_tokens")]
    input_per_million: Money,
    #[serde(rename = "completion", deserialize_with = "usd_per_million_tokens")]
    output_per_million: Money,
}

#[derive(Deserialize)]
struct ModelBenchmarkRow {
    model_permaslug: String,
    intelligence_index: Option<f64>,
}

impl TokenPricing {
    fn blended_per_million(&self) -> Decimal {
        (self.input_per_million.amount() * Decimal::from(3) + self.output_per_million.amount())
            / Decimal::from(4)
    }
}

impl OpenRouterModel {
    fn scored(self, benchmark_rows: &[ModelBenchmarkRow]) -> Option<ScoredModel> {
        let intelligence_index = benchmark_rows
            .iter()
            .filter(|benchmark_row| benchmark_row.model_permaslug == self.canonical_slug)
            .filter_map(|benchmark_row| benchmark_row.intelligence_index)
            .reduce(f64::max)?;
        Some(ScoredModel {
            intelligence_index,
            input_per_million: self.pricing.input_per_million,
            output_per_million: self.pricing.output_per_million,
            context_tokens: self.context_length,
            model: self.id,
        })
    }
}

impl ScoredModel {
    #[must_use]
    pub fn openrouter_page(&self) -> String {
        format!("{OPENROUTER_SITE_URL}/{}", self.model)
    }
}

impl OpenRouterModelRankings {
    fn ranked(
        openrouter_models: Vec<OpenRouterModel>,
        benchmark_rows: &[ModelBenchmarkRow],
        max_blended_per_million: Decimal,
    ) -> Self {
        let mut affordable: Vec<OpenRouterModel> = openrouter_models
            .into_iter()
            .filter(|model| {
                let canonical = !model.id.contains(':') && !model.id.starts_with('~');
                model.tool_calling
                    && model.pricing.input_per_million.is_positive()
                    && model.pricing.output_per_million.is_positive()
                    && canonical
                    && model.context_length >= AGENTIC_MINIMUM_CONTEXT_TOKENS
            })
            .filter(|model| model.pricing.blended_per_million() <= max_blended_per_million)
            .collect();
        affordable.sort_by(|left, right| left.id.cmp(&right.id));
        affordable.dedup_by(|left, right| left.id == right.id);
        let affordable_count = affordable.len();
        let mut best_first: Vec<ScoredModel> = affordable
            .into_iter()
            .filter_map(|model| model.scored(benchmark_rows))
            .collect();
        best_first
            .sort_by(|left, right| right.intelligence_index.total_cmp(&left.intelligence_index));
        Self {
            max_blended_per_million: usd(max_blended_per_million),
            unscored_count: affordable_count - best_first.len(),
            best_first,
        }
    }

    async fn poll(inputs: ModelRankingInputs) -> Result<Self, AuthenticatedFetchError> {
        let management_key = read_secret(&inputs.management_key)?;
        let authorization = format!("Bearer {management_key}");
        let benchmark_headers = [("Authorization", authorization.as_str())];
        let http_client = HttpJsonClient::default();
        let (openrouter_listing, benchmark_listing) = try_join!(
            http_client.get_json::<ModelListing<OpenRouterModel>>(OPENROUTER_MODELS_URL, &[]),
            http_client.get_json::<ModelListing<ModelBenchmarkRow>>(
                OPENROUTER_BENCHMARKS_URL,
                &benchmark_headers,
            ),
        )?;
        Ok(Self::ranked(
            openrouter_listing.data,
            &benchmark_listing.data,
            inputs.max_blended_per_million,
        ))
    }
}

impl SnapshotSource for OpenRouterModelRankings {
    type Error = AuthenticatedFetchError;
    type StreamInputs = OnBus<SystemBus, ModelRankingInputs>;

    const NAME: &'static str = "Best models within price cap";

    fn snapshot_stream(
        OnBus {
            bus: system_bus,
            inputs,
        }: Self::StreamInputs,
    ) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        internet_connectivity_gate::while_online(system_bus, move || {
            let inputs = inputs.clone();
            OPEN_ROUTER_MODEL_RANKINGS_POLLING.poll_deliveries(move || Self::poll(inputs.clone()))
        })
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::PeriodicPolling(OPEN_ROUTER_MODEL_RANKINGS_POLLING)
    }
}

fn lists_tool_calling<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    Vec::<String>::deserialize(deserializer).map(|parameters| {
        parameters
            .iter()
            .any(|parameter| parameter == TOOL_CALLING_PARAMETER)
    })
}

fn usd_per_million_tokens<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Money, D::Error> {
    let per_token_text = String::deserialize(deserializer)?;
    Decimal::from_str(&per_token_text)
        .map(|per_token| usd(per_token * Decimal::from(1_000_000)))
        .map_err(de::Error::custom)
}
