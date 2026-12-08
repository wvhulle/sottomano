use std::{
    collections::HashMap,
    convert::Infallible,
    env,
    future::ready,
    path::{Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

use docker_engine_sampler::DockerEngineSampler;
use futures::{Stream, StreamExt};
use serde::Deserialize;

use crate::{
    SnapshotFetch, SnapshotSource,
    backing_service_availability::{Availability, AvailabilityStreams},
    container_run_state::ContainerRunState,
    delivery_cadence_drivers::{
        CarriedRead, ChangeTriggerStreams, DeliveryCadence, PeriodicPolling, RereadSchedule,
        SamplingNeed, triggered_deliveries_with_recheck,
    },
    podman_container_engine::{
        libpod_running_containers::{
            ContainerPhase, EngineListing, EngineReadError, StoppedContainer,
            classified_engine_failure, created_by_ci_runner,
        },
        systemd_service_engine_discovery::EngineOwner,
    },
    system_protocol_clients::{
        http_json_client::UnixSocketJsonClient, inotify_file_presence::path_present,
        protocol_peer_reconnects::subscribed,
    },
};

mod docker_engine_sampler;
mod docker_events;

pub const DOCKER_API_ROOT: &str = "http://docker/v1.41";
const DOCKER_RUNNING_STATE: &str = "running";
const DOCKER_STOPPED_STATES: [&str; 2] = ["created", "exited"];
const DOCKER_POLL_PERIOD: Duration = Duration::from_secs(5);
const ROOTFUL_DOCKER_SOCKET: &str = "/run/docker.sock";
const ROOTLESS_DOCKER_SOCKET: &str = "docker.sock";
const RUNTIME_DIRECTORY_VARIABLE: &str = "XDG_RUNTIME_DIR";
const WOODPECKER_STEP_LABEL: &str = "wp_step";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DockerEngineSocket {
    pub owner: EngineOwner,
    pub socket_path: PathBuf,
}

#[must_use]
pub fn candidate_docker_sockets() -> Vec<DockerEngineSocket> {
    let rootful_socket = DockerEngineSocket {
        owner: EngineOwner::Root,
        socket_path: PathBuf::from(ROOTFUL_DOCKER_SOCKET),
    };
    let rootless_socket =
        env::var_os(RUNTIME_DIRECTORY_VARIABLE).map(|runtime_directory| DockerEngineSocket {
            owner: EngineOwner::YourUser,
            socket_path: PathBuf::from(runtime_directory).join(ROOTLESS_DOCKER_SOCKET),
        });
    [rootful_socket]
        .into_iter()
        .chain(rootless_socket)
        .collect()
}

#[derive(Deserialize)]
struct ListedDockerContainer {
    #[serde(rename = "Id")]
    id: String,
    #[serde(rename = "Names", default)]
    names: Vec<String>,
    #[serde(rename = "Image", default)]
    image: String,
    #[serde(rename = "Created", default)]
    created_unix_seconds: u64,
    #[serde(rename = "Labels", default)]
    labels: Option<HashMap<String, String>>,
    #[serde(rename = "State", default)]
    state: String,
}

impl ListedDockerContainer {
    fn container_name(&self) -> String {
        self.names.first().map_or_else(
            || self.id.chars().take(12).collect(),
            |listed_name| listed_name.trim_start_matches('/').to_owned(),
        )
    }

    fn phase(&self) -> ContainerPhase {
        if self.state.is_empty() || self.state == DOCKER_RUNNING_STATE {
            ContainerPhase::Running
        } else if DOCKER_STOPPED_STATES.contains(&self.state.as_str()) {
            if created_by_ci_runner(
                self.labels
                    .iter()
                    .flatten()
                    .map(|(label_key, _)| label_key.as_str()),
                &self.container_name(),
            ) {
                ContainerPhase::CiLeftover
            } else {
                ContainerPhase::Reusable
            }
        } else {
            ContainerPhase::Transitional
        }
    }

    fn shown_name(&self) -> String {
        self.step_label()
            .map_or_else(|| self.container_name(), str::to_owned)
    }

    fn stopped_container(&self) -> StoppedContainer {
        StoppedContainer {
            id: self.id.clone(),
            container_name: self.container_name(),
            shown_name: self.shown_name(),
            image: self.image.clone(),
            stopped_at: UNIX_EPOCH + Duration::from_secs(self.created_unix_seconds),
        }
    }

    fn step_label(&self) -> Option<&str> {
        self.labels
            .as_ref()?
            .get(WOODPECKER_STEP_LABEL)
            .map(String::as_str)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DockerEngineProbe {
    pub engine_availability: Availability,
}

impl SnapshotSource for DockerEngineProbe {
    type Error = Infallible;
    type StreamInputs = PathBuf;

    const NAME: &'static str = "Docker engine presence";

    fn snapshot_stream(socket_path: PathBuf) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        subscribed(socket_path, |socket_path| {
            ready(Ok(path_present(socket_path).map(|presence| {
                Ok(DockerEngineProbe {
                    engine_availability: presence,
                })
            })))
        })
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::LivePush
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockerContainerListing {
    pub id: String,
    pub container_name: String,
    pub run_state: ContainerRunState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockerEngineListing {
    pub listings: Vec<DockerContainerListing>,
}

impl DockerEngineListing {
    #[must_use]
    pub fn running_count(&self) -> usize {
        self.listings
            .iter()
            .filter(|listing| listing.run_state == ContainerRunState::Running)
            .count()
    }
}

impl SnapshotSource for DockerEngineListing {
    type Error = EngineReadError;
    type StreamInputs = PathBuf;

    const NAME: &'static str = "Docker container names";

    fn snapshot_stream(socket_path: PathBuf) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        let listed_socket = socket_path.clone();
        path_present(socket_path).while_available(
            move || {
                let listed_socket = listed_socket.clone();
                subscribed(listed_socket.clone(), |listed_socket| {
                    ready(Ok(docker_events::docker_container_event_triggers(
                        listed_socket.clone(),
                    )
                    .paced_rereads(
                        docker_events::TRIGGER_BURST_GAP,
                        move || {
                            let listed_socket = listed_socket.clone();
                            async move { listed_docker_names(&listed_socket).await }
                        },
                        |_: &Result<Self, EngineReadError>| RereadSchedule::WaitForTrigger,
                    )))
                })
            },
            || Err(EngineReadError::SocketMissing),
        )
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::LivePush
    }
}

async fn listed_docker_names(socket_path: &Path) -> Result<DockerEngineListing, EngineReadError> {
    let listed = UnixSocketJsonClient::new(socket_path)
        .get_json::<Vec<ListedDockerContainer>>(&format!("{DOCKER_API_ROOT}/containers/json?all=1"))
        .await;
    match listed {
        Ok(listed) => Ok(DockerEngineListing {
            listings: listed
                .iter()
                .filter_map(|container| {
                    let run_state = match container.phase() {
                        ContainerPhase::Running => ContainerRunState::Running,
                        ContainerPhase::Reusable => ContainerRunState::Stopped,
                        ContainerPhase::CiLeftover | ContainerPhase::Transitional => return None,
                    };
                    Some(DockerContainerListing {
                        id: container.id.clone(),
                        container_name: container.container_name(),
                        run_state,
                    })
                })
                .collect(),
        }),
        Err(fetch_failure) => Err(classified_engine_failure(socket_path, fetch_failure).await),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DockerEngineReadout {
    pub engine_listing: EngineListing,
}

impl SnapshotSource for DockerEngineReadout {
    type Error = EngineReadError;
    type StreamInputs = PathBuf;

    const NAME: &'static str = "Docker containers";

    fn snapshot_stream(socket_path: PathBuf) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        let sampled_socket = socket_path.clone();
        path_present(socket_path).while_available(
            move || {
                let sampled_socket = sampled_socket.clone();
                triggered_deliveries_with_recheck(
                    docker_events::docker_container_event_triggers(sampled_socket.clone()),
                    docker_events::TRIGGER_BURST_GAP,
                    PeriodicPolling::every(DOCKER_POLL_PERIOD),
                    DockerEngineSampler::new(sampled_socket),
                    |mut sampler| async move {
                        let snapshot_fetch = sampler
                            .sample()
                            .await
                            .map(|engine_listing| DockerEngineReadout { engine_listing });
                        CarriedRead {
                            carried_state: sampler,
                            snapshot_fetch,
                        }
                    },
                    |delivered: &Result<Self, EngineReadError>| {
                        delivered.as_ref().map_or(
                            SamplingNeed::KeepSampling,
                            |DockerEngineReadout {
                                 engine_listing: listing,
                             }| listing.sampling_need(),
                        )
                    },
                )
            },
            || Err(EngineReadError::SocketMissing),
        )
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        self.engine_listing
            .sampling_need()
            .cadence(PeriodicPolling::every(DOCKER_POLL_PERIOD))
    }
}
