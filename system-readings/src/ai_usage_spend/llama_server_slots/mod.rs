use crate::{
    PolledSource, ReadOnceSource, SourcePresence, backing_service_availability::Availability,
    system_protocol_clients::dbus_desktop_buses::ScopeBus,
};
mod llama_server_listings;

use std::{
    fmt,
    path::PathBuf,
    time::{Duration, Instant},
};

use futures::{Stream, StreamExt};
use serde::Deserialize;

use self::llama_server_listings::fetch_server;
use crate::{
    ReadCadence, Source,
    ai_usage_spend::token_quantities::{TokenCount, TokenRate},
    source_loops::{poll_loop, read_once_loop},
    system_protocol_clients::http_json_client::{self, HttpJsonClient},
    systemd_units_journal::{
        ScopedSystemdUnit, SystemdUnitScope, service_commands::ServiceCommand,
        unit_active_state::unit_running,
    },
};

const LLAMA_SERVER_POLLING: Duration = POLL_INTERVAL;

const POLL_INTERVAL: Duration = Duration::from_secs(2);
pub(crate) const LLAMA_SERVER_PROGRAM: &str = "llama-server";
const DEFAULT_HOST: &str = "127.0.0.1";
const DEFAULT_PORT: &str = "8080";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LlamaServerUnit {
    pub unit: ScopedSystemdUnit,
    pub endpoint: String,
}

impl LlamaServerUnit {
    #[must_use]
    pub fn discovered(scope: SystemdUnitScope, command: &ServiceCommand) -> Option<Self> {
        (command.program_name() == Some(LLAMA_SERVER_PROGRAM)).then(|| Self {
            unit: ScopedSystemdUnit {
                scope,
                unit_name: command.unit.clone(),
            },
            endpoint: format!(
                "http://{}:{}",
                command.argument("--host").unwrap_or(DEFAULT_HOST),
                command.argument("--port").unwrap_or(DEFAULT_PORT),
            ),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LlamaModelStatus {
    Downloading,
    Downloaded,
    Unloaded,
    Loading,
    Loaded,
    Sleeping,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ModelInstance {
    host: String,
    port: u16,
}

impl ModelInstance {
    fn url(&self, path: &str) -> String {
        format!("http://{}:{}/{path}", self.host, self.port)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChildInstance {
    Listening(ModelInstance),
    NotListening,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelFileArgument {
    Given(PathBuf),
    NotGiven,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LlamaModel {
    pub id: String,
    pub status: LlamaModelStatus,
    pub instance: ChildInstance,
    pub model_file: ModelFileArgument,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct LlamaSlotId(u32);

impl fmt::Display for LlamaSlotId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct LlamaTaskId(i64);

impl fmt::Display for LlamaTaskId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotTask {
    id: LlamaTaskId,
    pub prompt_tokens: TokenCount,
    pub decoded_tokens: TokenCount,
}

impl SlotTask {
    #[must_use]
    pub fn tokens(&self) -> TokenCount {
        self.prompt_tokens + self.decoded_tokens
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotWork {
    Processing,
    Idle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotAssignment {
    Assigned(SlotTask),
    Unassigned,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LlamaSlot {
    pub id: LlamaSlotId,
    pub context: TokenCount,
    pub work: SlotWork,
    pub task: SlotAssignment,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DecodeRate {
    Measured(TokenRate),
    Unmeasured,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LlamaServer {
    pub models: Vec<LlamaModel>,
    pub slots: Vec<LlamaSlot>,
    pub generation_rate: DecodeRate,
    sampled_at: Instant,
}

impl LlamaServer {
    #[must_use]
    pub fn resident_model(&self) -> Option<&LlamaModel> {
        self.models.iter().find(|model| {
            matches!(
                model.status,
                LlamaModelStatus::Loading | LlamaModelStatus::Loaded | LlamaModelStatus::Sleeping
            )
        })
    }

    pub fn busy_slots(&self) -> impl Iterator<Item = &LlamaSlot> {
        self.slots
            .iter()
            .filter(|slot| slot.work == SlotWork::Processing)
    }

    fn rated_since(self, previous: &Self) -> Self {
        let measured_rate = {
            let elapsed = self
                .sampled_at
                .checked_duration_since(previous.sampled_at)
                .expect("the previous slot sample was taken earlier");
            let decoded: Vec<TokenCount> = self
                .busy_slots()
                .filter_map(|slot| {
                    let SlotAssignment::Assigned(task) = slot.task else {
                        return None;
                    };
                    let earlier_slot = previous
                        .slots
                        .iter()
                        .find(|earlier| earlier.id == slot.id)?;
                    let SlotAssignment::Assigned(before) = earlier_slot.task else {
                        return None;
                    };
                    if before.id != task.id {
                        return None;
                    }
                    let Some(decoded_since) =
                        task.decoded_tokens.checked_sub(before.decoded_tokens)
                    else {
                        tracing::debug!(
                            task = %task.id,
                            slot = %slot.id,
                            "llama slots: task decoded fewer tokens than before"
                        );
                        return None;
                    };
                    Some(decoded_since)
                })
                .collect();
            (!elapsed.is_zero() && !decoded.is_empty())
                .then(|| decoded.into_iter().sum::<TokenCount>().per_second(elapsed))
        };
        Self {
            generation_rate: measured_rate.map_or(DecodeRate::Unmeasured, DecodeRate::Measured),
            ..self
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LlamaServerError {
    #[error("the llama-server unit is not running")]
    UnitStopped,
    #[error("{0}")]
    Fetch(#[from] http_json_client::Error),
}

impl From<LlamaServerError> for SourcePresence {
    fn from(failure: LlamaServerError) -> Self {
        match failure {
            LlamaServerError::UnitStopped => SourcePresence::Absent,
            LlamaServerError::Fetch(_) => SourcePresence::Present,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AvailableLlamaModels {
    pub models: Vec<LlamaModel>,
}

impl From<&LlamaServer> for AvailableLlamaModels {
    fn from(server: &LlamaServer) -> Self {
        let resident = server.resident_model();
        AvailableLlamaModels {
            models: server
                .models
                .iter()
                .filter(|model| Some(*model) != resident)
                .cloned()
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Hash)]
pub struct LlamaServerSource {
    pub scope_bus: ScopeBus,
    pub llama_server_unit: LlamaServerUnit,
}

impl Source for LlamaServerSource {
    type Value = LlamaServer;
    type SourceError = LlamaServerError;

    const NAME: &'static str = "Llama server";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        unit_running(&self.scope_bus, &self.llama_server_unit.unit).map(|availability| {
            match availability {
                Availability::Available => Ok(()),
                Availability::Unavailable => Err(LlamaServerError::UnitStopped),
            }
        })
    }

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        poll_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Polled {
            period: Self::POLL_PERIOD,
        }
    }
}

#[derive(Default)]
pub enum ServerSampleHistory {
    #[default]
    Unsampled,
    Sampled(LlamaServer),
}

#[derive(Default)]
pub struct LlamaServerSampler {
    http_client: HttpJsonClient,
    previous: ServerSampleHistory,
}

impl PolledSource for LlamaServerSource {
    const POLL_PERIOD: Duration = LLAMA_SERVER_POLLING;

    type PollState = LlamaServerSampler;

    async fn poll(
        &self,
        sampler: &mut LlamaServerSampler,
    ) -> Result<LlamaServer, Self::SourceError> {
        let fetched = fetch_server(&sampler.http_client, &self.llama_server_unit.endpoint).await?;
        let rated_server = match &sampler.previous {
            ServerSampleHistory::Unsampled => LlamaServer {
                generation_rate: DecodeRate::Unmeasured,
                ..fetched
            },
            ServerSampleHistory::Sampled(previous) => fetched.rated_since(previous),
        };
        sampler.previous = ServerSampleHistory::Sampled(rated_server.clone());
        Ok(rated_server)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Modalities {
    pub vision: bool,
    pub audio: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LlamaModelProps {
    #[serde(rename = "model_path")]
    pub path: PathBuf,
    #[serde(rename = "model_ftype")]
    pub quantization: String,
    pub total_slots: u32,
    #[serde(rename = "build_info")]
    pub build: String,
    pub modalities: Modalities,
}

#[derive(Debug, Clone, Hash)]
pub struct LlamaModelPropsSource {
    pub model_instance: ModelInstance,
}

impl Source for LlamaModelPropsSource {
    type Value = LlamaModelProps;
    type SourceError = http_json_client::Error;

    const NAME: &'static str = "Model";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        read_once_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::ReadOnce
    }
}

impl ReadOnceSource for LlamaModelPropsSource {
    async fn read_once(&self) -> Result<LlamaModelProps, Self::SourceError> {
        let instance = self.model_instance.clone();
        async move {
            HttpJsonClient::default()
                .get_json(&instance.url("props"), &[])
                .await
        }
        .await
    }
}
