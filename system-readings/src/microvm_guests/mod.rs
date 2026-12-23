use sottomano_system_ids::ProcessId;

use crate::{PolledSource, blocking_background_work::blocking_poll};
pub mod hypervisor_command_lines;

use std::{
    fs,
    path::PathBuf,
    time::{Duration, SystemTime},
};

use bytesize::ByteSize;
use futures::Stream;
use procfs::process::all_processes;

use crate::{
    ReadCadence, Source,
    microvm_guests::hypervisor_command_lines::{
        HypervisorApiSocket, HypervisorLaunch, HypervisorMachineName, LaunchConfigFile,
        MicrovmHypervisor, launched_hypervisor, parsed_launch, with_firecracker_config,
    },
    source_loops::{ChangeWatchFailure, poll_loop},
    system_protocol_clients::{
        dbus_desktop_buses::SystemBus,
        procfs_process_scan::scan_processes,
        procfs_process_tree::ProcessTable,
        sysfs_attribute_reads::FileReadError,
        sysfs_cgroup_memory::{
            cgroup_directory_of_process, read_cgroup_memory, unit_cgroup_enclosing,
        },
    },
    systemd_units_journal::template_instance_units::listed_template_instances,
};

const MICROVM_UNITS_POLLING: Duration = MACHINE_POLL_PERIOD;

const MICROVM_PROBE_POLLING: Duration = PRESENCE_POLL_PERIOD;
const MACHINE_POLL_PERIOD: Duration = Duration::from_secs(5);
const PRESENCE_POLL_PERIOD: Duration = Duration::from_secs(30);
pub const MICROVM_UNIT_PREFIX: &str = "microvm@";
const MICROVM_UNIT_TEMPLATES: [&str; 1] = ["microvm"];
const SERVICE_UNIT_SUFFIX: &str = ".service";
const CLOUD_HYPERVISOR_COMM_PREFIX: &str = "cloud-hypervis";
const HYPERVISOR_COMM_NAMES: [&str; 4] = ["firecracker", "crosvm", "lkvm", "kvmtool"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MicrovmProbe {
    pub running_count: usize,
}

#[derive(Debug, Clone, Hash)]
pub struct MicrovmProbeSource;

impl Source for MicrovmProbeSource {
    type Value = MicrovmProbe;
    type SourceError = FileReadError;

    const NAME: &'static str = "MicroVM presence";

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

impl PolledSource for MicrovmProbeSource {
    const POLL_PERIOD: Duration = MICROVM_PROBE_POLLING;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<MicrovmProbe, Self::SourceError> {
        blocking_poll(move || {
            Ok(MicrovmProbe {
                running_count: counted_hypervisor_processes()?,
            })
        })
        .await
    }
}

fn hypervisor_comm_name_matches(comm_name: &str) -> bool {
    let comm_name = comm_name.trim();
    let unwrapped_name = comm_name.strip_prefix('.').unwrap_or(comm_name);
    HYPERVISOR_COMM_NAMES.contains(&unwrapped_name)
        || unwrapped_name.starts_with(CLOUD_HYPERVISOR_COMM_PREFIX)
}

fn counted_hypervisor_processes() -> Result<usize, FileReadError> {
    Ok(all_processes()?
        .filter_map(|listed_process| {
            listed_process
                .inspect_err(|listing_failure| {
                    tracing::debug!(error = %listing_failure, "microvm guests: skipping unlistable process");
                })
                .ok()
        })
        .filter_map(|process| {
            process
                .stat()
                .inspect_err(|stat_failure| {
                    tracing::debug!(process = process.pid, error = %stat_failure, "microvm guests: cannot read stat");
                })
                .ok()
        })
        .filter(|stat| hypervisor_comm_name_matches(&stat.comm))
        .count())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MicrovmGuestListing {
    pub pid: ProcessId,
    pub machine_name: String,
}

#[derive(Debug, Clone, Hash)]
pub struct MicrovmGuestListingsSource;

impl Source for MicrovmGuestListingsSource {
    type Value = Vec<MicrovmGuestListing>;
    type SourceError = FileReadError;

    const NAME: &'static str = "MicroVM machine names";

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

impl PolledSource for MicrovmGuestListingsSource {
    const POLL_PERIOD: Duration = MICROVM_UNITS_POLLING;

    type PollState = ();

    async fn poll(
        &self,
        _poll_state: &mut (),
    ) -> Result<Vec<MicrovmGuestListing>, Self::SourceError> {
        blocking_poll(listed_machines).await
    }
}

fn displayed_machine_name(
    named_machine: HypervisorMachineName,
    hypervisor: MicrovmHypervisor,
    pid: ProcessId,
) -> String {
    match named_machine {
        HypervisorMachineName::Named(machine_name) => machine_name,
        HypervisorMachineName::Unnamed => format!("{} {pid}", hypervisor.product_name()),
    }
}

fn listed_machines() -> Result<Vec<MicrovmGuestListing>, FileReadError> {
    let process_scan =
        scan_processes(|scanned| launched_hypervisor(&scanned.command_line).is_some())?;
    let mut listings: Vec<MicrovmGuestListing> = process_scan
        .matched_processes
        .iter()
        .filter_map(|scanned| {
            let hypervisor = launched_hypervisor(&scanned.command_line)?;
            Some(MicrovmGuestListing {
                pid: scanned.pid,
                machine_name: displayed_machine_name(
                    parsed_launch(hypervisor, &scanned.command_line).named_machine,
                    hypervisor,
                    scanned.pid,
                ),
            })
        })
        .collect();
    listings.sort_by(|first, second| first.machine_name.cmp(&second.machine_name));
    Ok(listings)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnclosingUnit {
    Service(String),
    Unscoped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MicrovmGuest {
    pub listing: MicrovmGuestListing,
    pub hypervisor: MicrovmHypervisor,
    pub enclosing_unit: EnclosingUnit,
    pub launch: HypervisorLaunch,
    pub started_at: SystemTime,
    pub memory_in_use: ByteSize,
}

#[derive(Debug, Clone, Hash)]
pub struct MicrovmGuestsSource;

impl Source for MicrovmGuestsSource {
    type Value = Vec<MicrovmGuest>;
    type SourceError = FileReadError;

    const NAME: &'static str = "MicroVMs";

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

impl PolledSource for MicrovmGuestsSource {
    const POLL_PERIOD: Duration = MICROVM_UNITS_POLLING;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<Vec<MicrovmGuest>, Self::SourceError> {
        blocking_poll(scanned_machines).await
    }
}

fn enclosing_unit(pid: ProcessId) -> EnclosingUnit {
    enclosing_unit_name(pid).map_or(EnclosingUnit::Unscoped, EnclosingUnit::Service)
}

fn enclosing_unit_name(pid: ProcessId) -> Option<String> {
    let process_cgroup = cgroup_directory_of_process(pid)?;
    let unit_cgroup = unit_cgroup_enclosing(&process_cgroup)?;
    let unit_directory_name = unit_cgroup.file_name()?;
    Some(
        unit_directory_name
            .to_str()
            .expect("systemd escapes unit names to ascii")
            .to_owned(),
    )
}

fn microvm_instance_name(unit_name: &str) -> Option<&str> {
    unit_name
        .strip_prefix(MICROVM_UNIT_PREFIX)?
        .strip_suffix(SERVICE_UNIT_SUFFIX)
}

struct HypervisorProcess {
    pid: ProcessId,
    hypervisor: MicrovmHypervisor,
    launch: HypervisorLaunch,
    started_at: SystemTime,
}

fn shown_machine(
    hypervisor_process: HypervisorProcess,
    process_table: &ProcessTable,
) -> MicrovmGuest {
    let enclosing_unit = enclosing_unit(hypervisor_process.pid);
    let microvm_name = match &enclosing_unit {
        EnclosingUnit::Service(unit_name) => microvm_instance_name(unit_name),
        EnclosingUnit::Unscoped => None,
    };
    let memory_in_use = microvm_name
        .and_then(|_| cgroup_directory_of_process(hypervisor_process.pid))
        .and_then(|process_cgroup| {
            read_cgroup_memory(unit_cgroup_enclosing(&process_cgroup)?).map(|sample| sample.current)
        })
        .unwrap_or_else(|| process_table.tree_totals(hypervisor_process.pid).resident);
    let machine_name = match microvm_name {
        Some(microvm_name) => microvm_name.to_owned(),
        None => displayed_machine_name(
            hypervisor_process.launch.named_machine.clone(),
            hypervisor_process.hypervisor,
            hypervisor_process.pid,
        ),
    };
    MicrovmGuest {
        listing: MicrovmGuestListing {
            pid: hypervisor_process.pid,
            machine_name,
        },
        hypervisor: hypervisor_process.hypervisor,
        enclosing_unit,
        launch: hypervisor_process.launch,
        started_at: hypervisor_process.started_at,
        memory_in_use,
    }
}

fn read_launch(hypervisor: MicrovmHypervisor, command_line: &[String]) -> HypervisorLaunch {
    let launch = parsed_launch(hypervisor, command_line);
    match launch.config_file.clone() {
        LaunchConfigFile::Given(config_file) if hypervisor == MicrovmHypervisor::Firecracker => {
            match fs::read_to_string(&config_file) {
                Ok(config_text) => with_firecracker_config(launch, &config_text),
                Err(_) => launch,
            }
        }
        LaunchConfigFile::Given(_) | LaunchConfigFile::CommandLineOnly => launch,
    }
}

fn scanned_machines() -> Result<Vec<MicrovmGuest>, FileReadError> {
    let process_scan =
        scan_processes(|scanned| launched_hypervisor(&scanned.command_line).is_some())?;
    let mut details: Vec<MicrovmGuest> = process_scan
        .matched_processes
        .iter()
        .filter_map(|scanned| {
            let hypervisor = launched_hypervisor(&scanned.command_line)?;
            Some(HypervisorProcess {
                pid: scanned.pid,
                hypervisor,
                launch: read_launch(hypervisor, &scanned.command_line),
                started_at: scanned.started_at,
            })
        })
        .map(|hypervisor_process| shown_machine(hypervisor_process, &process_scan.process_table))
        .collect();
    details.sort_by(|first, second| first.listing.machine_name.cmp(&second.listing.machine_name));
    Ok(details)
}

#[must_use]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MicrovmUnit {
    pub instance_name: String,
    pub unit_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MicrovmUnits {
    pub units: Vec<MicrovmUnit>,
}

#[derive(Debug, Clone, Hash)]
pub struct MicrovmUnitsSource {
    pub system_bus: SystemBus,
}

impl Source for MicrovmUnitsSource {
    type Value = MicrovmUnits;
    type SourceError = ChangeWatchFailure;

    const NAME: &'static str = "MicroVM units";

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

impl PolledSource for MicrovmUnitsSource {
    const POLL_PERIOD: Duration = MICROVM_UNITS_POLLING;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<MicrovmUnits, Self::SourceError> {
        let system_bus = self.system_bus.clone();
        let system_bus = system_bus.connection;
        {
            let system_bus = system_bus.clone();
            async move {
                let units = listed_template_instances(&system_bus, &MICROVM_UNIT_TEMPLATES)
                    .await?
                    .into_iter()
                    .map(|template_unit| MicrovmUnit {
                        instance_name: template_unit.instance_name,
                        unit_name: template_unit.unit_name,
                    })
                    .collect();
                Ok(MicrovmUnits { units })
            }
        }
        .await
    }
}

#[must_use]
pub fn power_button_socket(machine: &MicrovmGuest) -> Option<&PathBuf> {
    match &machine.launch.api_socket {
        HypervisorApiSocket::Listening(api_socket) if machine.hypervisor.has_power_button_api() => {
            Some(api_socket)
        }
        HypervisorApiSocket::Listening(_) | HypervisorApiSocket::NotOpened => None,
    }
}
