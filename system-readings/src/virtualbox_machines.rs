use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, SystemTime},
};

use bytesize::ByteSize;
use futures::Stream;
use sottomano_app_integration::finished_commands::{self, successful_stdout};
use sottomano_system_ids::ProcessId;

use crate::{
    PolledSource, ReadCadence, Source,
    blocking_background_work::blocking_poll,
    guest_machine_sizing::{GuestCoreCount, GuestMemorySize},
    source_loops::poll_loop,
    system_protocol_clients::{
        procfs_process_scan::{ScannedProcess, program_stem, readable_text, scan_processes},
        sysfs_attribute_reads::FileReadError,
    },
};

const VIRTUAL_BOX_MACHINE_LISTINGS_POLLING: Duration = MACHINE_POLL_PERIOD;

const VIRTUAL_BOX_MACHINE_PROBE_POLLING: Duration = PROBE_POLL_PERIOD;

const MACHINE_POLL_PERIOD: Duration = Duration::from_secs(5);
const PROBE_POLL_PERIOD: Duration = Duration::from_secs(30);
const VIRTUALBOX_VM_PROGRAMS: [&str; 3] = ["VBoxHeadless", "VirtualBoxVM", "VBoxSDL"];
const DEFAULT_MACHINE_FOLDER: &str = "VirtualBox VMs";
const VIRTUALBOX_MANAGER_PROGRAM: &str = "VBoxManage";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualBoxMachineProbe {
    pub running_count: usize,
}

#[derive(Debug, Clone, Hash)]
pub struct VirtualBoxMachineProbeSource;

impl Source for VirtualBoxMachineProbeSource {
    type Value = VirtualBoxMachineProbe;
    type SourceError = FileReadError;

    const NAME: &'static str = "VirtualBox presence";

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

impl PolledSource for VirtualBoxMachineProbeSource {
    const POLL_PERIOD: Duration = VIRTUAL_BOX_MACHINE_PROBE_POLLING;

    type PollState = ();

    async fn poll(
        &self,
        _poll_state: &mut (),
    ) -> Result<VirtualBoxMachineProbe, Self::SourceError> {
        blocking_poll(probed_machines).await
    }
}

fn probed_machines() -> Result<VirtualBoxMachineProbe, FileReadError> {
    let process_scan = scan_processes(|scanned| {
        program_stem(&scanned.command_line)
            .is_some_and(|program| VIRTUALBOX_VM_PROGRAMS.contains(&program))
    })?;
    Ok(VirtualBoxMachineProbe {
        running_count: process_scan.matched_processes.len(),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualBoxMachineListing {
    pub pid: ProcessId,
    pub machine_name: String,
    pub machine_reference: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisteredVirtualBoxMachine {
    pub machine_name: String,
    pub machine_uuid: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualBoxMachineListings {
    pub listings: Vec<VirtualBoxMachineListing>,
    pub stopped_machines: Vec<RegisteredVirtualBoxMachine>,
}

#[derive(Debug, Clone, Hash)]
pub struct VirtualBoxMachineListingsSource;

impl Source for VirtualBoxMachineListingsSource {
    type Value = VirtualBoxMachineListings;
    type SourceError = FileReadError;

    const NAME: &'static str = "VirtualBox machine names";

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

impl PolledSource for VirtualBoxMachineListingsSource {
    const POLL_PERIOD: Duration = VIRTUAL_BOX_MACHINE_LISTINGS_POLLING;

    type PollState = ();

    async fn poll(
        &self,
        _poll_state: &mut (),
    ) -> Result<VirtualBoxMachineListings, Self::SourceError> {
        blocking_poll(named_machines).await
    }
}

fn named_machines() -> Result<VirtualBoxMachineListings, FileReadError> {
    let process_scan = scan_processes(|scanned| {
        program_stem(&scanned.command_line)
            .is_some_and(|program| VIRTUALBOX_VM_PROGRAMS.contains(&program))
    })?;
    let mut listings: Vec<VirtualBoxMachineListing> = process_scan
        .matched_processes
        .iter()
        .filter_map(listed_machine)
        .collect();
    listings.sort_by(|first, second| first.machine_name.cmp(&second.machine_name));
    let stopped_machines = stopped_among(registered_machines(), &listings);
    Ok(VirtualBoxMachineListings {
        listings,
        stopped_machines,
    })
}

fn listed_machine(scanned: &ScannedProcess) -> Option<VirtualBoxMachineListing> {
    let machine_reference =
        option_value(&scanned.command_line, &["--startvm", "-startvm", "-s"])?.to_owned();
    let machine_name = option_value(&scanned.command_line, &["--comment", "-comment"])
        .map_or_else(|| machine_reference.clone(), str::to_owned);
    Some(VirtualBoxMachineListing {
        pid: scanned.pid,
        machine_name,
        machine_reference,
    })
}

fn registered_machines() -> Vec<RegisteredVirtualBoxMachine> {
    match successful_stdout(
        VIRTUALBOX_MANAGER_PROGRAM,
        Command::new(VIRTUALBOX_MANAGER_PROGRAM)
            .args(["list", "vms"])
            .output(),
    ) {
        Ok(machine_list) => parsed_machine_list(&machine_list),
        Err(finished_commands::Error::NotInstalled { .. }) => Vec::new(),
        Err(list_failure) => {
            tracing::debug!(%list_failure, "registered VirtualBox machines unreadable");
            Vec::new()
        }
    }
}

fn parsed_machine_list(machine_list: &str) -> Vec<RegisteredVirtualBoxMachine> {
    machine_list
        .lines()
        .filter_map(|machine_line| {
            let (quoted_name, braced_uuid) = machine_line.trim().rsplit_once(' ')?;
            Some(RegisteredVirtualBoxMachine {
                machine_name: quoted_name.strip_prefix('"')?.strip_suffix('"')?.to_owned(),
                machine_uuid: braced_uuid.strip_prefix('{')?.strip_suffix('}')?.to_owned(),
            })
        })
        .collect()
}

fn stopped_among(
    registered: Vec<RegisteredVirtualBoxMachine>,
    running: &[VirtualBoxMachineListing],
) -> Vec<RegisteredVirtualBoxMachine> {
    registered
        .into_iter()
        .filter(|machine| {
            !running.iter().any(|listing| {
                listing.machine_reference == machine.machine_uuid
                    || listing.machine_reference == machine.machine_name
            })
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VirtualBoxFrontend {
    Headless,
    Windowed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VirtualBoxSettingsFile {
    Found(PathBuf),
    NotInDefaultFolder,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualBoxMachine {
    pub listing: VirtualBoxMachineListing,
    pub frontend: VirtualBoxFrontend,
    pub guest_memory: GuestMemorySize,
    pub guest_cores: GuestCoreCount,
    pub settings_file: VirtualBoxSettingsFile,
    pub started_at: SystemTime,
    pub memory_in_use: ByteSize,
}

#[derive(Debug, Clone, Hash)]
pub struct VirtualBoxMachinesSource;

impl Source for VirtualBoxMachinesSource {
    type Value = Vec<VirtualBoxMachine>;
    type SourceError = FileReadError;

    const NAME: &'static str = "VirtualBox machines";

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

impl PolledSource for VirtualBoxMachinesSource {
    const POLL_PERIOD: Duration = VIRTUAL_BOX_MACHINE_LISTINGS_POLLING;

    type PollState = ();

    async fn poll(
        &self,
        _poll_state: &mut (),
    ) -> Result<Vec<VirtualBoxMachine>, Self::SourceError> {
        blocking_poll(scanned_machines).await
    }
}

fn option_value<'arguments>(
    command_line: &'arguments [String],
    option_names: &[&str],
) -> Option<&'arguments str> {
    command_line
        .windows(2)
        .find(|argument_pair| option_names.contains(&argument_pair[0].as_str()))
        .map(|argument_pair| argument_pair[1].as_str())
}

fn quoted_attribute<'settings>(
    settings_text: &'settings str,
    element_start: &str,
    attribute_name: &str,
) -> Option<&'settings str> {
    let element_text = &settings_text[settings_text.find(element_start)?..];
    let element_text = &element_text[..element_text.find('>')?];
    let attribute_marker = format!("{attribute_name}=\"");
    let after_marker =
        &element_text[element_text.find(&attribute_marker)? + attribute_marker.len()..];
    Some(&after_marker[..after_marker.find('"')?])
}

#[derive(Debug, PartialEq, Eq)]
struct MachineSettings {
    guest_memory: GuestMemorySize,
    guest_cores: GuestCoreCount,
}

const UNREADABLE_SETTINGS: MachineSettings = MachineSettings {
    guest_memory: GuestMemorySize::HypervisorDefault,
    guest_cores: GuestCoreCount::HypervisorDefault,
};

fn parsed_machine_settings(settings_text: &str) -> MachineSettings {
    MachineSettings {
        guest_memory: quoted_attribute(settings_text, "<Memory ", "RAMSize")
            .and_then(|ram_mebibytes| {
                ram_mebibytes
                    .parse()
                    .inspect_err(|parse_failure| {
                        tracing::warn!(%ram_mebibytes, error = %parse_failure, "virtualbox: RAMSize is malformed");
                    })
                    .ok()
            })
            .map_or(GuestMemorySize::HypervisorDefault, |ram_mebibytes| {
                GuestMemorySize::Configured(ByteSize::mib(ram_mebibytes))
            }),
        guest_cores: quoted_attribute(settings_text, "<CPU", "count")
            .and_then(|cpu_count| {
                cpu_count
                    .parse()
                    .inspect_err(|parse_failure| {
                        tracing::warn!(%cpu_count, error = %parse_failure, "virtualbox: CPU count is malformed");
                    })
                    .ok()
            })
            .or_else(|| settings_text.contains("<CPU").then_some(1))
            .map_or(
                GuestCoreCount::HypervisorDefault,
                GuestCoreCount::Configured,
            ),
    }
}

fn default_settings_file(machine_name: &str) -> Option<PathBuf> {
    let home_directory = PathBuf::from(env::var_os("HOME")?);
    Some(
        home_directory
            .join(DEFAULT_MACHINE_FOLDER)
            .join(machine_name)
            .join(format!("{machine_name}.vbox")),
    )
}

fn scanned_machines() -> Result<Vec<VirtualBoxMachine>, FileReadError> {
    let process_scan = scan_processes(|scanned| {
        program_stem(&scanned.command_line)
            .is_some_and(|program| VIRTUALBOX_VM_PROGRAMS.contains(&program))
    })?;
    let mut details: Vec<VirtualBoxMachine> = process_scan
        .matched_processes
        .iter()
        .filter_map(|scanned| {
            let listing = listed_machine(scanned)?;
            let settings_file = default_settings_file(&listing.machine_name)
                .filter(|settings_file| settings_file.is_file())
                .map_or(
                    VirtualBoxSettingsFile::NotInDefaultFolder,
                    VirtualBoxSettingsFile::Found,
                );
            let settings = match &settings_file {
                VirtualBoxSettingsFile::Found(settings_path) => readable_text(settings_path)
                    .map_or(UNREADABLE_SETTINGS, |settings_text| {
                        parsed_machine_settings(&settings_text)
                    }),
                VirtualBoxSettingsFile::NotInDefaultFolder => UNREADABLE_SETTINGS,
            };
            Some(VirtualBoxMachine {
                listing,
                frontend: if program_stem(&scanned.command_line) == Some("VBoxHeadless") {
                    VirtualBoxFrontend::Headless
                } else {
                    VirtualBoxFrontend::Windowed
                },
                guest_memory: settings.guest_memory,
                guest_cores: settings.guest_cores,
                settings_file,
                started_at: scanned.started_at,
                memory_in_use: process_scan.process_table.tree_totals(scanned.pid).resident,
            })
        })
        .collect();
    details.sort_by(|first, second| first.listing.machine_name.cmp(&second.listing.machine_name));
    Ok(details)
}

#[must_use]
pub fn settings_folder(machine: &VirtualBoxMachine) -> Option<&Path> {
    match &machine.settings_file {
        VirtualBoxSettingsFile::Found(settings_path) => settings_path.parent(),
        VirtualBoxSettingsFile::NotInDefaultFolder => None,
    }
}
