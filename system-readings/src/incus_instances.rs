use std::{
    collections::BTreeMap,
    convert::Infallible,
    future::ready,
    path::{Path, PathBuf},
    time::Duration,
};

use bytesize::ByteSize;
use futures::{Stream, StreamExt};
use serde::Deserialize;

use crate::{
    PolledSource, PushedSource, Source,
    backing_service_availability::Availability,
    container_family_snapshots::{FamilyDetails, FamilyListings},
    container_run_state::ContainerRunState,
    container_runtime_facts::ContainerMemoryUse,
    podman_container_engine::libpod_running_containers::{
        EngineReadError, classified_engine_failure,
    },
    system_protocol_clients::{
        http_json_client::UnixSocketJsonClient, inotify_file_presence::path_present,
        peer_subscription::subscribed,
    },
};

pub const INCUS_API_ROOT: &str = "http://incus/1.0";
const INSTANCE_POLL_PERIOD: Duration = Duration::from_secs(5);
const RUNNING_STATUS: &str = "Running";
const GLOBAL_ADDRESS_SCOPE: &str = "global";
const LOOPBACK_INTERFACE: &str = "lo";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstanceDaemonProbe {
    pub daemon_availability: Availability,
}

impl Source for InstanceDaemonProbe {
    type SourceError = Infallible;
    type SourceInputs = InstanceDaemon;

    const NAME: &'static str = "Incus daemon presence";
}

impl PushedSource for InstanceDaemonProbe {
    fn pushed_values(
        instance_daemon: InstanceDaemon,
    ) -> impl Stream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        subscribed(instance_daemon, |instance_daemon| {
            ready(Ok(path_present(instance_daemon.socket_path()).map(
                |presence| {
                    Ok(InstanceDaemonProbe {
                        daemon_availability: presence,
                    })
                },
            )))
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DaemonInstanceListing {
    pub instance_name: String,
    pub project_name: String,
    pub kind: InstanceKind,
    pub run_state: ContainerRunState,
    pub status_text: String,
}

async fn read_daemon_instance_listings(
    socket_path: &Path,
) -> Result<FamilyListings<DaemonInstanceListing>, EngineReadError> {
    let listing: Result<InstanceListingReply, _> = UnixSocketJsonClient::new(socket_path)
        .get_json(&format!(
            "{INCUS_API_ROOT}/instances?recursion=1&all-projects=true"
        ))
        .await;
    match listing {
        Ok(listing) => {
            let mut listings: Vec<DaemonInstanceListing> = listing
                .metadata
                .into_iter()
                .map(|listed| DaemonInstanceListing::from(&listed))
                .collect();
            listings.sort_by(|first, second| first.instance_name.cmp(&second.instance_name));
            Ok(FamilyListings { listings })
        }
        Err(fetch_failure) => Err(classified_engine_failure(socket_path, fetch_failure).await),
    }
}

impl Source for FamilyListings<DaemonInstanceListing> {
    type SourceError = EngineReadError;
    type SourceInputs = InstanceDaemon;

    const NAME: &'static str = "Incus instance names";

    fn gate(
        inputs: &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let instance_daemon: InstanceDaemon = *inputs;
        path_present(instance_daemon.socket_path()).map(|availability| match availability {
            Availability::Available => Ok(()),
            Availability::Unavailable => Err(EngineReadError::SocketMissing),
        })
    }
}

impl PolledSource for FamilyListings<DaemonInstanceListing> {
    const POLL_PERIOD: Duration = INSTANCE_POLL_PERIOD;

    type PollState = ();

    async fn poll(
        inputs: &Self::SourceInputs,
        _poll_state: &mut (),
    ) -> Result<Self, Self::SourceError> {
        read_daemon_instance_listings(&inputs.socket_path()).await
    }
}

fn listed_instance_kind(instance_type: &str) -> InstanceKind {
    if instance_type == "virtual-machine" {
        InstanceKind::VirtualMachine
    } else {
        InstanceKind::Container
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum InstanceDaemon {
    Incus,
    Lxd,
}

impl InstanceDaemon {
    #[must_use]
    pub const fn product_name(self) -> &'static str {
        match self {
            InstanceDaemon::Incus => "Incus",
            InstanceDaemon::Lxd => "LXD",
        }
    }

    #[must_use]
    pub fn socket_path(self) -> PathBuf {
        PathBuf::from(match self {
            InstanceDaemon::Incus => "/var/lib/incus/unix.socket",
            InstanceDaemon::Lxd => "/var/lib/lxd/unix.socket",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceKind {
    Container,
    VirtualMachine,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DaemonInstance {
    pub listing: DaemonInstanceListing,
    pub memory_in_use: ContainerMemoryUse,
    pub global_addresses: Vec<String>,
    pub image_description: InstanceImageDescription,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstanceImageDescription {
    Described(String),
    Undescribed,
}

#[derive(Deserialize)]
struct InstanceAddress {
    #[serde(default)]
    address: String,
    #[serde(default)]
    scope: String,
}

#[derive(Deserialize)]
struct InstanceNetworkInterface {
    #[serde(default)]
    addresses: Vec<InstanceAddress>,
}

#[derive(Deserialize)]
struct InstanceMemoryState {
    #[serde(default)]
    usage: u64,
}

#[derive(Deserialize)]
struct InstanceRuntimeState {
    memory: Option<InstanceMemoryState>,
    network: Option<BTreeMap<String, InstanceNetworkInterface>>,
}

#[derive(Deserialize)]
struct ListedInstance {
    name: String,
    #[serde(default)]
    project: String,
    #[serde(rename = "type", default)]
    instance_type: String,
    #[serde(default)]
    status: String,
    state: Option<InstanceRuntimeState>,
    #[serde(default)]
    config: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct InstanceListingReply {
    metadata: Vec<ListedInstance>,
}

impl From<&ListedInstance> for DaemonInstanceListing {
    fn from(listed: &ListedInstance) -> Self {
        DaemonInstanceListing {
            instance_name: listed.name.clone(),
            project_name: listed.project.clone(),
            kind: listed_instance_kind(&listed.instance_type),
            run_state: if listed.status == RUNNING_STATUS {
                ContainerRunState::Running
            } else {
                ContainerRunState::Stopped
            },
            status_text: listed.status.clone(),
        }
    }
}

impl From<ListedInstance> for DaemonInstance {
    fn from(listed: ListedInstance) -> Self {
        let listing = DaemonInstanceListing::from(&listed);
        let runtime_state = listed
            .state
            .filter(|_| listing.run_state == ContainerRunState::Running);
        let global_addresses = runtime_state
            .as_ref()
            .and_then(|runtime_state| runtime_state.network.as_ref())
            .into_iter()
            .flat_map(|interfaces| interfaces.iter())
            .filter(|(interface_name, _)| interface_name.as_str() != LOOPBACK_INTERFACE)
            .flat_map(|(_, interface)| interface.addresses.iter())
            .filter(|interface_address| interface_address.scope == GLOBAL_ADDRESS_SCOPE)
            .map(|interface_address| interface_address.address.clone())
            .collect();
        DaemonInstance {
            listing,
            memory_in_use: runtime_state
                .and_then(|runtime_state| runtime_state.memory)
                .map(|memory_state| ByteSize::b(memory_state.usage))
                .filter(|usage| usage.as_u64() > 0)
                .into(),
            global_addresses,
            image_description: listed.config.get("image.description").cloned().map_or(
                InstanceImageDescription::Undescribed,
                InstanceImageDescription::Described,
            ),
        }
    }
}

async fn read_daemon_instances(
    socket_path: &Path,
) -> Result<FamilyDetails<DaemonInstance>, EngineReadError> {
    let listing: Result<InstanceListingReply, _> = UnixSocketJsonClient::new(socket_path)
        .get_json(&format!(
            "{INCUS_API_ROOT}/instances?recursion=2&all-projects=true"
        ))
        .await;
    match listing {
        Ok(listing) => {
            let mut details: Vec<DaemonInstance> = listing
                .metadata
                .into_iter()
                .map(DaemonInstance::from)
                .collect();
            details.sort_by(|first, second| {
                first
                    .listing
                    .instance_name
                    .cmp(&second.listing.instance_name)
            });
            Ok(FamilyDetails { details })
        }
        Err(fetch_failure) => Err(classified_engine_failure(socket_path, fetch_failure).await),
    }
}

impl Source for FamilyDetails<DaemonInstance> {
    type SourceError = EngineReadError;
    type SourceInputs = InstanceDaemon;

    const NAME: &'static str = "Incus instances";

    fn gate(
        inputs: &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let instance_daemon: InstanceDaemon = *inputs;
        path_present(instance_daemon.socket_path()).map(|availability| match availability {
            Availability::Available => Ok(()),
            Availability::Unavailable => Err(EngineReadError::SocketMissing),
        })
    }
}

impl PolledSource for FamilyDetails<DaemonInstance> {
    const POLL_PERIOD: Duration = INSTANCE_POLL_PERIOD;

    type PollState = ();

    async fn poll(
        inputs: &Self::SourceInputs,
        _poll_state: &mut (),
    ) -> Result<Self, Self::SourceError> {
        read_daemon_instances(&inputs.socket_path()).await
    }
}
