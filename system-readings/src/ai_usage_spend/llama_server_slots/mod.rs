use crate::{
    SourcePresence, delivery_cadence_drivers::DeliveryCadence,
    system_protocol_clients::dbus_desktop_buses::ScopeBus,
};
mod llama_server_listings;

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use futures::{Stream, StreamExt, stream};
use serde::Deserialize;

use self::llama_server_listings::fetch_server;
use crate::{
    DerivedSource, SnapshotFetch, SnapshotSource,
    ai_usage_spend::token_quantities::{TokenCount, TokenRate},
    backing_service_availability::AvailabilityStreams,
    delivery_cadence_drivers::PeriodicPolling,
    system_protocol_clients::{
        dbus_desktop_buses::OnBus,
        http_json_client::{self, HttpJsonClient},
    },
    systemd_units_journal::{
        ScopedSystemdUnit, SystemdUnitScope, service_commands::ServiceCommand,
        unit_active_state::unit_running,
    },
};

const LLAMA_SERVER_POLLING: PeriodicPolling = PeriodicPolling::every(POLL_INTERVAL);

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotTask {
    id: i64,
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
    pub id: u32,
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

    fn rated_since(self, previous: Option<&Self>) -> Self {
        let measured_rate = previous.and_then(|previous| {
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
                            "llama slots: task {} in slot {} decoded fewer tokens than before",
                            task.id,
                            slot.id
                        );
                        return None;
                    };
                    Some(decoded_since)
                })
                .collect();
            (!elapsed.is_zero() && !decoded.is_empty())
                .then(|| decoded.into_iter().sum::<TokenCount>().per_second(elapsed))
        });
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

impl DerivedSource for AvailableLlamaModels {
    type Base = LlamaServer;

    const NAME: &'static str = "Available models";

    fn derive(server: &LlamaServer) -> Self {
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

impl SnapshotSource for LlamaServer {
    type Error = LlamaServerError;
    type StreamInputs = OnBus<ScopeBus, LlamaServerUnit>;

    const NAME: &'static str = "Llama server";

    fn snapshot_stream(
        watch: OnBus<ScopeBus, LlamaServerUnit>,
    ) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        let OnBus {
            bus: scope_bus,
            inputs: server,
        } = watch;
        let running = unit_running(OnBus {
            bus: scope_bus,
            inputs: server.unit.clone(),
        });
        running.while_available(
            move || {
                let endpoint = server.endpoint.clone();
                let http_client = HttpJsonClient::default();
                let mut previous = None;
                LLAMA_SERVER_POLLING
                    .poll_deliveries(move || {
                        let endpoint = endpoint.clone();
                        let http_client = http_client.clone();
                        async move { Ok(fetch_server(&http_client, &endpoint).await?) }
                    })
                    .map(move |delivery| match delivery {
                        Ok(server) => {
                            let rated_server = server.rated_since(previous.as_ref());
                            previous = Some(rated_server.clone());
                            Ok(rated_server)
                        }
                        Err(failure) => Err(failure),
                    })
            },
            || Err(LlamaServerError::UnitStopped),
        )
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::PeriodicPolling(LLAMA_SERVER_POLLING)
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

impl SnapshotSource for LlamaModelProps {
    type Error = http_json_client::Error;
    type StreamInputs = ModelInstance;

    const NAME: &'static str = "Model";

    fn snapshot_stream(instance: ModelInstance) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        stream::once(async move {
            HttpJsonClient::default()
                .get_json(&instance.url("props"), &[])
                .await
        })
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::SingleRead
    }
}
