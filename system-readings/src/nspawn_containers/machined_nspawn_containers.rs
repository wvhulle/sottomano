use std::{
    collections::BTreeMap,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use futures::{Stream, StreamExt, stream::FusedStream};
use sottomano_system_ids::ProcessId;

use crate::{
    PushPolledSource, ReadCadence, Source,
    container_runtime_facts::{ContainerMemoryUse, ContainerStartTime},
    source_loops::{
        ChangeWatchFailure, SamplingNeed, debounced, push_poll_cadence, push_poll_loop,
    },
    system_protocol_clients::{
        dbus_desktop_buses::SystemBus, sysfs_cgroup_memory::unit_memory_of_process,
    },
    systemd_units_journal::{
        machined_machine_registry::{
            MachineClass, RegisteredMachineListing, machine_set_changes, registered_machine_at,
            registered_machine_listings,
        },
        template_instance_units::{TemplateInstanceUnit, listed_template_instances},
        unit_active_state::UnitActivity,
    },
};

pub const CONTAINER_POLL_PERIOD: Duration = Duration::from_secs(5);
const TRIGGER_BURST_GAP: Duration = Duration::from_millis(200);
const CONTAINER_UNIT_TEMPLATES: [&str; 2] = ["container", "systemd-nspawn"];
const SERVICE_UNIT_SUFFIX: &str = ".service";
const IPV4_ADDRESS_FAMILY: i32 = 2;
const IPV6_ADDRESS_FAMILY: i32 = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisteredContainerMachine {
    pub leader_pid: ProcessId,
    pub started_at: ContainerStartTime,
    pub ip_addresses: Vec<IpAddr>,
    pub root_directory: PathBuf,
    pub memory_in_use: ContainerMemoryUse,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContainerRegistration {
    Registered(RegisteredContainerMachine),
    Unregistered,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NspawnContainer {
    pub machine_name: String,
    pub unit_name: String,
    pub activity: UnitActivity,
    pub registration: ContainerRegistration,
}

impl NspawnContainer {
    #[must_use]
    pub fn controllable_service(&self) -> Option<&str> {
        Some(self.unit_name.as_str()).filter(|unit_name| unit_name.ends_with(SERVICE_UNIT_SUFFIX))
    }

    #[must_use]
    pub fn registered_machine(&self) -> Option<&RegisteredContainerMachine> {
        match &self.registration {
            ContainerRegistration::Registered(registered_machine) => Some(registered_machine),
            ContainerRegistration::Unregistered => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NspawnContainersReadout {
    pub containers: Vec<NspawnContainer>,
}

struct RegisteredContainerStatus {
    machine_name: String,
    unit_name: String,
    registered_machine: RegisteredContainerMachine,
}

fn ip_address_from(address_family: i32, address_bytes: &[u8]) -> Option<IpAddr> {
    match address_family {
        IPV4_ADDRESS_FAMILY => <[u8; 4]>::try_from(address_bytes)
            .inspect_err(|length_failure| {
                tracing::warn!(?address_bytes, error = %length_failure, "machined: ipv4 address has wrong length");
            })
            .ok()
            .map(|octets| IpAddr::V4(Ipv4Addr::from(octets))),
        IPV6_ADDRESS_FAMILY => <[u8; 16]>::try_from(address_bytes)
            .inspect_err(|length_failure| {
                tracing::warn!(?address_bytes, error = %length_failure, "machined: ipv6 address has wrong length");
            })
            .ok()
            .map(|octets| IpAddr::V6(Ipv6Addr::from(octets))),
        _ => None,
    }
}

fn wall_time_from_realtime_micros(realtime_micros: u64) -> Option<SystemTime> {
    (realtime_micros > 0).then(|| UNIX_EPOCH + Duration::from_micros(realtime_micros))
}

fn merged_containers(
    registered_samples: Vec<RegisteredContainerStatus>,
    discovered_units: Vec<TemplateInstanceUnit>,
) -> Vec<NspawnContainer> {
    let mut containers_by_name: BTreeMap<String, NspawnContainer> = discovered_units
        .into_iter()
        .map(|discovered_unit| {
            (
                discovered_unit.instance_name.clone(),
                NspawnContainer {
                    machine_name: discovered_unit.instance_name,
                    unit_name: discovered_unit.unit_name,
                    activity: discovered_unit.activity,
                    registration: ContainerRegistration::Unregistered,
                },
            )
        })
        .collect();
    for registered_sample in registered_samples {
        let container = containers_by_name
            .entry(registered_sample.machine_name.clone())
            .or_insert_with(|| NspawnContainer {
                machine_name: registered_sample.machine_name,
                unit_name: String::new(),
                activity: UnitActivity::Running,
                registration: ContainerRegistration::Unregistered,
            });
        if !registered_sample.unit_name.is_empty() {
            container.unit_name = registered_sample.unit_name;
        }
        if container.activity == UnitActivity::Stopped {
            container.activity = UnitActivity::Running;
        }
        container.registration =
            ContainerRegistration::Registered(registered_sample.registered_machine);
    }
    containers_by_name.into_values().collect()
}

async fn registered_container_status(
    system_bus: &zbus::Connection,
    listing: RegisteredMachineListing,
) -> Option<RegisteredContainerStatus> {
    let machine_proxy = registered_machine_at(system_bus, listing.machine_path)
        .await
        .inspect_err(|proxy_error| {
            tracing::debug!(machine_name = %listing.machine_name, error = %proxy_error, "machined");
        })
        .ok()?;
    let ip_addresses = machine_proxy
        .get_addresses()
        .await
        .unwrap_or_else(|address_error| {
            tracing::debug!(machine_name = %listing.machine_name, error = %address_error, "machined addresses");
            Vec::new()
        })
        .into_iter()
        .filter_map(|(address_family, address_bytes)| {
            ip_address_from(address_family, &address_bytes)
        })
        .collect();
    let leader_pid = match machine_proxy.leader().await.map(ProcessId::try_from) {
        Ok(Ok(leader_pid)) => leader_pid,
        Ok(Err(not_a_process)) => {
            tracing::debug!(machine = %listing.machine_name, error = %not_a_process, "machined leader is no process");
            return None;
        }
        Err(leader_error) => {
            tracing::debug!(machine = %listing.machine_name, error = %leader_error, "machined leader unreadable");
            return None;
        }
    };
    Some(RegisteredContainerStatus {
        unit_name: machine_proxy.unit().await.unwrap_or_else(|unit_error| {
            tracing::debug!(machine_name = %listing.machine_name, error = %unit_error, "machined unit");
            String::new()
        }),
        registered_machine: RegisteredContainerMachine {
            memory_in_use: unit_memory_of_process(leader_pid).map_or(
                ContainerMemoryUse::Unaccounted,
                ContainerMemoryUse::Measured,
            ),
            leader_pid,
            started_at: machine_proxy
                .timestamp()
                .await
                .inspect_err(|timestamp_error| {
                    tracing::debug!(machine_name = %listing.machine_name, error = %timestamp_error, "machined timestamp");
                })
                .ok()
                .and_then(wall_time_from_realtime_micros)
                .map_or(
                    ContainerStartTime::Unrecorded,
                    ContainerStartTime::StartedAt,
                ),
            ip_addresses,
            root_directory: PathBuf::from(machine_proxy.root_directory().await.unwrap_or_else(
                |root_error| {
                    tracing::debug!(machine_name = %listing.machine_name, error = %root_error, "machined root");
                    String::new()
                },
            )),
        },
        machine_name: listing.machine_name,
    })
}

async fn registered_container_statuses(
    system_bus: &zbus::Connection,
) -> Vec<RegisteredContainerStatus> {
    let listings = match registered_machine_listings(system_bus).await {
        Ok(listings) => listings,
        Err(listing_error) => {
            tracing::debug!(error = %listing_error, "machined listing");
            return Vec::new();
        }
    };
    let mut registered_samples = Vec::new();
    for listing in listings
        .into_iter()
        .filter(|listing| listing.class() == MachineClass::Container)
    {
        if let Some(registered_sample) = registered_container_status(system_bus, listing).await {
            registered_samples.push(registered_sample);
        }
    }
    registered_samples
}

async fn read_container_listing(system_bus: &zbus::Connection) -> NspawnContainersReadout {
    let registered_samples = registered_container_statuses(system_bus).await;
    let discovered_units = listed_template_instances(system_bus, &CONTAINER_UNIT_TEMPLATES)
        .await
        .unwrap_or_else(|unit_listing_error| {
            tracing::debug!(error = %unit_listing_error, "container units");
            Vec::new()
        });
    NspawnContainersReadout {
        containers: merged_containers(registered_samples, discovered_units),
    }
}

#[derive(Debug, Clone, Hash)]
pub struct NspawnContainersReadoutSource {
    pub system_bus: SystemBus,
}

impl Source for NspawnContainersReadoutSource {
    type Value = NspawnContainersReadout;
    type SourceError = ChangeWatchFailure;

    const NAME: &'static str = "Nspawn containers";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        push_poll_loop(self)
    }

    fn read_cadence(value: &Self::Value) -> ReadCadence {
        push_poll_cadence::<Self>(value)
    }
}

impl PushPolledSource for NspawnContainersReadoutSource {
    type PollState = ();

    fn change_triggers(
        &self,
    ) -> impl FusedStream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let system_bus = &self.system_bus;
        debounced(
            machine_set_changes(system_bus.connection.clone()),
            TRIGGER_BURST_GAP,
        )
        .map(|trigger| trigger.map_err(ChangeWatchFailure::from))
        .fuse()
    }

    async fn poll(
        &self,
        _poll_state: &mut (),
    ) -> Result<NspawnContainersReadout, Self::SourceError> {
        let system_bus = &self.system_bus;
        Ok(read_container_listing(&system_bus.connection).await)
    }

    fn poll_period(_value: &Self::Value) -> Duration {
        CONTAINER_POLL_PERIOD
    }

    fn sampling_need(value: &Self::Value) -> SamplingNeed {
        if value.containers.iter().any(|container| {
            matches!(container.registration, ContainerRegistration::Registered(_))
                || matches!(
                    container.activity,
                    UnitActivity::Starting | UnitActivity::Stopping
                )
        }) {
            SamplingNeed::KeepSampling
        } else {
            SamplingNeed::Settled
        }
    }
}
