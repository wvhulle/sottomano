use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use bytesize::ByteSize;
use futures::Stream;
use sottomano_system_ids::ProcessId;

use crate::{
    PolledSource, ReadCadence, Source,
    blocking_background_work::blocking_poll,
    guest_machine_sizing::{GuestCoreCount, GuestMemorySize},
    source_loops::poll_loop,
    system_protocol_clients::{
        procfs_process_scan::{program_stem, readable_text, scan_processes},
        sysfs_attribute_reads::FileReadError,
    },
};

const VMWARE_MACHINE_PROBE_POLLING: Duration = PROBE_POLL_PERIOD;

const MACHINE_POLL_PERIOD: Duration = Duration::from_secs(5);
const PROBE_POLL_PERIOD: Duration = Duration::from_secs(30);
const VMX_PROGRAM: &str = "vmware-vmx";
const VMX_EXTENSION: &str = ".vmx";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VmwareMachineProbe {
    pub running_count: usize,
}

#[derive(Debug, Clone, Hash)]
pub struct VmwareMachineProbeSource;

impl Source for VmwareMachineProbeSource {
    type Value = VmwareMachineProbe;
    type SourceError = FileReadError;

    const NAME: &'static str = "VMware presence";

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

impl PolledSource for VmwareMachineProbeSource {
    const POLL_PERIOD: Duration = VMWARE_MACHINE_PROBE_POLLING;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<VmwareMachineProbe, Self::SourceError> {
        blocking_poll(probed_machines).await
    }
}

fn probed_machines() -> Result<VmwareMachineProbe, FileReadError> {
    let process_scan =
        scan_processes(|scanned| program_stem(&scanned.command_line) == Some(VMX_PROGRAM))?;
    Ok(VmwareMachineProbe {
        running_count: process_scan.matched_processes.len(),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VmwareMachineListing {
    pub pid: ProcessId,
    pub machine_name: String,
    pub configuration_file: PathBuf,
}

#[derive(Debug, Clone, Hash)]
pub struct VmwareMachineListingsSource;

impl Source for VmwareMachineListingsSource {
    type Value = Vec<VmwareMachineListing>;
    type SourceError = FileReadError;

    const NAME: &'static str = "VMware machine names";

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

impl PolledSource for VmwareMachineListingsSource {
    const POLL_PERIOD: Duration = MACHINE_POLL_PERIOD;

    type PollState = ();

    async fn poll(
        &self,
        _poll_state: &mut (),
    ) -> Result<Vec<VmwareMachineListing>, Self::SourceError> {
        blocking_poll(named_machines).await
    }
}

fn named_machines() -> Result<Vec<VmwareMachineListing>, FileReadError> {
    let process_scan =
        scan_processes(|scanned| program_stem(&scanned.command_line) == Some(VMX_PROGRAM))?;
    let mut listings: Vec<VmwareMachineListing> = process_scan
        .matched_processes
        .iter()
        .filter_map(|scanned| {
            let configuration_file = vmx_configuration_file(&scanned.command_line)?;
            Some(VmwareMachineListing {
                pid: scanned.pid,
                machine_name: file_stem_text(&configuration_file),
                configuration_file,
            })
        })
        .collect();
    listings.sort_by(|first, second| first.machine_name.cmp(&second.machine_name));
    Ok(listings)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VmwareGuestOs {
    Declared(String),
    Undeclared,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VmwareMachine {
    pub listing: VmwareMachineListing,
    pub guest_os: VmwareGuestOs,
    pub guest_memory: GuestMemorySize,
    pub guest_cores: GuestCoreCount,
    pub started_at: SystemTime,
    pub memory_in_use: ByteSize,
}

#[derive(Debug, Clone, Hash)]
pub struct VmwareMachinesSource;

impl Source for VmwareMachinesSource {
    type Value = Vec<VmwareMachine>;
    type SourceError = FileReadError;

    const NAME: &'static str = "VMware machines";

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

impl PolledSource for VmwareMachinesSource {
    const POLL_PERIOD: Duration = MACHINE_POLL_PERIOD;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<Vec<VmwareMachine>, Self::SourceError> {
        blocking_poll(scanned_machines).await
    }
}

fn parsed_vmx_entries(vmx_text: &str) -> HashMap<String, String> {
    vmx_text
        .lines()
        .filter_map(|vmx_line| vmx_line.split_once('='))
        .map(|(vmx_key, vmx_value)| {
            (
                vmx_key.trim().to_lowercase(),
                vmx_value.trim().trim_matches('"').to_owned(),
            )
        })
        .collect()
}

fn vmx_configuration_file(command_line: &[String]) -> Option<PathBuf> {
    command_line
        .iter()
        .rev()
        .find(|argument| argument.ends_with(VMX_EXTENSION))
        .map(PathBuf::from)
}

fn file_stem_text(configuration_file: &Path) -> String {
    configuration_file
        .file_stem()
        .map_or_else(String::new, |file_stem| file_stem.display().to_string())
}

fn scanned_machines() -> Result<Vec<VmwareMachine>, FileReadError> {
    let process_scan =
        scan_processes(|scanned| program_stem(&scanned.command_line) == Some(VMX_PROGRAM))?;
    let mut details: Vec<VmwareMachine> = process_scan
        .matched_processes
        .iter()
        .filter_map(|scanned| {
            let configuration_file = vmx_configuration_file(&scanned.command_line)?;
            let vmx_entries = readable_text(&configuration_file)
                .map(|vmx_text| parsed_vmx_entries(&vmx_text))
                .unwrap_or_default();
            Some(VmwareMachine {
                listing: VmwareMachineListing {
                    pid: scanned.pid,
                    machine_name: vmx_entries
                        .get("displayname")
                        .cloned()
                        .unwrap_or_else(|| file_stem_text(&configuration_file)),
                    configuration_file: configuration_file.clone(),
                },
                guest_os: vmx_entries
                    .get("guestos")
                    .cloned()
                    .map_or(VmwareGuestOs::Undeclared, VmwareGuestOs::Declared),
                guest_memory: vmx_entries
                    .get("memsize")
                    .and_then(|memory_mebibytes| {
                        memory_mebibytes
                            .parse()
                            .inspect_err(|parse_failure| {
                                tracing::warn!(%memory_mebibytes, configuration_file = %configuration_file.display(), error = %parse_failure, "vmware: memsize is malformed");
                            })
                            .ok()
                    })
                    .map_or(GuestMemorySize::HypervisorDefault, |memory_mebibytes| {
                        GuestMemorySize::Configured(ByteSize::mib(memory_mebibytes))
                    }),
                guest_cores: vmx_entries
                    .get("numvcpus")
                    .and_then(|cpu_count| {
                        cpu_count
                            .parse()
                            .inspect_err(|parse_failure| {
                                tracing::warn!(%cpu_count, configuration_file = %configuration_file.display(), error = %parse_failure, "vmware: numvcpus is malformed");
                            })
                            .ok()
                    })
                    .map_or(
                        GuestCoreCount::HypervisorDefault,
                        GuestCoreCount::Configured,
                    ),
                started_at: scanned.started_at,
                memory_in_use: process_scan.process_table.tree_totals(scanned.pid).resident,
            })
        })
        .collect();
    details.sort_by(|first, second| first.listing.machine_name.cmp(&second.listing.machine_name));
    Ok(details)
}
