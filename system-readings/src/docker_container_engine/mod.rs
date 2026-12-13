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
    BackoffSource, PushPolledSource, PushedSource, Source,
    backing_service_availability::Availability,
    blocking_background_work::PreparedOnce,
    container_run_state::ContainerRunState,
    podman_container_engine::{
        libpod_running_containers::{
            ContainerPhase, EngineListing, EngineReadError, StoppedContainer,
            classified_engine_failure, created_by_ci_runner,
        },
        systemd_service_engine_discovery::EngineOwner,
    },
    source_loops::{ChangeTriggerStreams, RereadSchedule, SamplingNeed, debounced},
    system_protocol_clients::{
        http_json_client::UnixSocketJsonClient, inotify_file_presence::path_present,
        peer_subscription::subscribed,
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

impl Source for DockerEngineProbe {
    type SourceError = Infallible;
    type SourceInputs = PathBuf;

    const NAME: &'static str = "Docker engine presence";
}

impl PushedSource for DockerEngineProbe {
    fn pushed_values(
        socket_path: PathBuf,
    ) -> impl Stream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        subscribed(socket_path, |socket_path| {
            ready(Ok(path_present(socket_path).map(|presence| {
                Ok(DockerEngineProbe {
                    engine_availability: presence,
                })
            })))
        })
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

impl Source for DockerEngineListing {
    type SourceError = EngineReadError;
    type SourceInputs = PathBuf;

    const NAME: &'static str = "Docker container names";

    fn gate(
        inputs: &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let socket_path: PathBuf = inputs.clone();
        path_present(socket_path).map(|availability| match availability {
            Availability::Available => Ok(()),
            Availability::Unavailable => Err(EngineReadError::SocketMissing),
        })
    }
}

impl PushedSource for DockerEngineListing {
    fn pushed_values(
        inputs: Self::SourceInputs,
    ) -> impl Stream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        let socket_path: PathBuf = inputs;
        let listed_socket = socket_path.clone();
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

impl Source for DockerEngineReadout {
    type SourceError = EngineReadError;
    type SourceInputs = PathBuf;

    const NAME: &'static str = "Docker containers";

    fn gate(
        socket_path: &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        path_present(socket_path.clone()).map(|availability| match availability {
            Availability::Available => Ok(()),
            Availability::Unavailable => Err(EngineReadError::SocketMissing),
        })
    }
}

impl PushPolledSource for DockerEngineReadout {
    type PollState = PreparedOnce<DockerEngineSampler>;

    fn change_triggers(
        socket_path: &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        debounced(
            docker_events::docker_container_event_triggers(socket_path.clone()),
            docker_events::TRIGGER_BURST_GAP,
        )
        .map(|trigger| trigger.map_err(EngineReadError::from))
    }

    async fn poll(
        socket_path: &Self::SourceInputs,
        sampler: &mut PreparedOnce<DockerEngineSampler>,
    ) -> Result<Self, Self::SourceError> {
        sampler
            .prepared_with(|| DockerEngineSampler::new(socket_path.clone()))
            .sample()
            .await
            .map(|engine_listing| DockerEngineReadout { engine_listing })
    }

    fn poll_period(&self) -> Duration {
        DOCKER_POLL_PERIOD
    }

    fn sampling_need(&self) -> SamplingNeed {
        self.engine_listing.sampling_need()
    }
}

impl BackoffSource for DockerEngineReadout {
    const RETRY_DELAY: Duration = DOCKER_POLL_PERIOD;
}
