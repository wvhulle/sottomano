use std::{
    collections::{HashMap, HashSet},
    ops::Range,
    path::PathBuf,
    time::{Duration, Instant, SystemTime},
};

use bytesize::ByteSize;
use futures::{Stream, StreamExt, stream, stream::FusedStream};
use rustix::process::getuid;
use sottomano_system_ids::{ProcessId, UserId};

use crate::{
    PushPolledSource, ReadCadence, Source,
    blocking_background_work::{PreparedOnce, blocking},
    qemu_virtual_machines::{
        libvirt_domain_control::{
            LIBVIRT_DOMAIN_CONTROL_BUILT, inactive_libvirt_domains, libvirt_run_states,
        },
        machined_libvirt_machines::libvirt_leader_pids,
        procfs_launch_context::traced_launch_context,
        procfs_qemu_processes::{
            ProcessWorkingDirectory, QemuProcess, SubordinateUidRange, account_names_by_uid,
            scanned_qemu_processes, subordinate_uid_ranges,
        },
        qemu_command_line_arguments::{QemuLaunchArguments, QmpSocketAccess},
        qmp_monitor_events::{GuestRunState, query_qmp_run_state},
    },
    source_loops::{ChangeWatchFailure, debounced, push_poll_cadence, push_poll_loop},
    system_protocol_clients::{
        dbus_desktop_buses::SystemBus,
        procfs_process_tree::{CpuTickCheckpoints, ProcessTreeCpuLoad},
    },
    systemd_units_journal::machined_machine_registry::machine_set_changes,
};

pub const VIRTUAL_MACHINE_POLL_PERIOD: Duration = Duration::from_secs(5);
const TRIGGER_BURST_GAP: Duration = Duration::from_millis(200);
const NIX_BUILD_ACCOUNT_PREFIX: &str = "nixbld";
const AUTO_ALLOCATED_BUILD_UIDS: Range<u32> = 872_415_232..880_803_840;
const QMP_PROBES_IN_FLIGHT: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VirtualMachineOrigin {
    SessionUser,
    NixosTestBuild,
    LibvirtDomain,
    OtherAccount(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuestPowerControl {
    QmpSocket(PathBuf),
    LibvirtDomain(String),
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchContext {
    Named(String),
    Unidentified,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RunningVirtualMachine {
    pub pid: ProcessId,
    pub origin: VirtualMachineOrigin,
    pub launch_context: LaunchContext,
    pub launch: QemuLaunchArguments,
    pub run_state: GuestRunState,
    pub power_control: GuestPowerControl,
    pub started_at: SystemTime,
    pub cpu_load: ProcessTreeCpuLoad,
    pub resident_memory: ByteSize,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VirtualMachinesReadout {
    pub machines: Vec<RunningVirtualMachine>,
    pub inactive_domains: Vec<String>,
}

fn virtual_machine_origin(
    qemu_process: &QemuProcess,
    libvirt_pids: &HashSet<ProcessId>,
    session_uid: UserId,
    known_accounts: &KnownAccounts,
) -> VirtualMachineOrigin {
    if libvirt_pids.contains(&qemu_process.pid) {
        return VirtualMachineOrigin::LibvirtDomain;
    }
    if qemu_process.owner_uid == session_uid {
        return VirtualMachineOrigin::SessionUser;
    }
    let owner_uid = qemu_process.owner_uid;
    match known_accounts.names_by_uid.get(&owner_uid) {
        Some(account_name) if account_name.starts_with(NIX_BUILD_ACCOUNT_PREFIX) => {
            VirtualMachineOrigin::NixosTestBuild
        }
        Some(account_name) => VirtualMachineOrigin::OtherAccount(account_name.clone()),
        None if AUTO_ALLOCATED_BUILD_UIDS.contains(&u32::from(owner_uid)) => {
            VirtualMachineOrigin::NixosTestBuild
        }
        None => VirtualMachineOrigin::OtherAccount(
            known_accounts
                .subordinate_ranges
                .iter()
                .find(|subordinate_range| subordinate_range.contains(owner_uid))
                .map_or_else(
                    || owner_uid.to_string(),
                    |subordinate_range| format!("a container of {}", subordinate_range.owner_name),
                ),
        ),
    }
}

#[derive(Default)]
struct KnownAccounts {
    names_by_uid: HashMap<UserId, String>,
    subordinate_ranges: Vec<SubordinateUidRange>,
}

fn read_known_accounts() -> KnownAccounts {
    KnownAccounts {
        names_by_uid: account_names_by_uid(),
        subordinate_ranges: subordinate_uid_ranges(),
    }
}

fn resolved_launch_arguments(qemu_process: &QemuProcess) -> QemuLaunchArguments {
    let launch = QemuLaunchArguments::parsed(&qemu_process.command_line);
    match &qemu_process.working_directory {
        ProcessWorkingDirectory::Readable(working_directory) => QemuLaunchArguments {
            qmp_socket: launch.qmp_socket.resolved_in(working_directory),
            ..launch
        },
        ProcessWorkingDirectory::Unreadable => launch,
    }
}

struct IdentifiedQemuProcess {
    qemu_process: QemuProcess,
    launch: QemuLaunchArguments,
    origin: VirtualMachineOrigin,
}

enum QmpStatus {
    Connected {
        socket_path: PathBuf,
        run_state: GuestRunState,
    },
    Unreachable,
}

async fn probe_qmp_status(qmp_socket: QmpSocketAccess) -> QmpStatus {
    let Some(socket_path) = qmp_socket.connectable_path() else {
        return QmpStatus::Unreachable;
    };
    match query_qmp_run_state(socket_path).await {
        Ok(run_state) => QmpStatus::Connected {
            socket_path: socket_path.to_path_buf(),
            run_state,
        },
        Err(failure) => {
            tracing::debug!(socket_path = %socket_path.display(), error = %failure, "qmp");
            QmpStatus::Unreachable
        }
    }
}

async fn probed_qmp_statuses(identified_processes: &[IdentifiedQemuProcess]) -> Vec<QmpStatus> {
    stream::iter(
        identified_processes
            .iter()
            .map(|identified| identified.launch.qmp_socket.clone())
            .collect::<Vec<QmpSocketAccess>>(),
    )
    .map(probe_qmp_status)
    .buffered(QMP_PROBES_IN_FLIGHT)
    .collect()
    .await
}

fn guest_power_control(
    identified: &IdentifiedQemuProcess,
    qmp_status: &QmpStatus,
) -> GuestPowerControl {
    if identified.origin == VirtualMachineOrigin::LibvirtDomain && LIBVIRT_DOMAIN_CONTROL_BUILT {
        return GuestPowerControl::LibvirtDomain(identified.launch.machine_name.clone());
    }
    match qmp_status {
        QmpStatus::Connected { socket_path, .. } => {
            GuestPowerControl::QmpSocket(socket_path.clone())
        }
        QmpStatus::Unreachable => GuestPowerControl::Unavailable,
    }
}

pub struct VirtualMachineSampler {
    system_bus: zbus::Connection,
    session_uid: UserId,
    checkpoints_by_pid: CpuTickCheckpoints<ProcessId>,
}

impl VirtualMachineSampler {
    fn new(system_bus: zbus::Connection) -> Self {
        Self {
            system_bus,
            session_uid: UserId::from(getuid()),
            checkpoints_by_pid: CpuTickCheckpoints::default(),
        }
    }

    async fn sample(&mut self) -> VirtualMachinesReadout {
        let scan = blocking("qemu process scan", scanned_qemu_processes).await;
        let inactive_domains = blocking("libvirt inactive domains", inactive_libvirt_domains).await;
        if scan.qemu_processes.is_empty() {
            self.checkpoints_by_pid.clear();
            return VirtualMachinesReadout {
                machines: Vec::new(),
                inactive_domains,
            };
        }
        let libvirt_pids = libvirt_leader_pids(&self.system_bus).await;
        let session_uid = self.session_uid;
        let known_accounts = if scan
            .qemu_processes
            .iter()
            .any(|qemu_process| qemu_process.owner_uid != session_uid)
        {
            blocking("account names", read_known_accounts).await
        } else {
            KnownAccounts::default()
        };
        let identified_processes: Vec<IdentifiedQemuProcess> = scan
            .qemu_processes
            .into_iter()
            .map(|qemu_process| IdentifiedQemuProcess {
                launch: resolved_launch_arguments(&qemu_process),
                origin: virtual_machine_origin(
                    &qemu_process,
                    &libvirt_pids,
                    session_uid,
                    &known_accounts,
                ),
                qemu_process,
            })
            .collect();
        let libvirt_domain_names: Vec<String> = identified_processes
            .iter()
            .filter(|identified| identified.origin == VirtualMachineOrigin::LibvirtDomain)
            .map(|identified| identified.launch.machine_name.clone())
            .collect();
        let libvirt_states = if libvirt_domain_names.is_empty() {
            HashMap::new()
        } else {
            blocking("libvirt domain states", move || {
                libvirt_run_states(&libvirt_domain_names)
            })
            .await
        };
        let live_pids: HashSet<ProcessId> = identified_processes
            .iter()
            .map(|identified| identified.qemu_process.pid)
            .collect();
        self.checkpoints_by_pid
            .retain_keys(|pid| live_pids.contains(pid));
        let qmp_statuses = probed_qmp_statuses(&identified_processes).await;
        let taken_at = Instant::now();
        let mut machines: Vec<RunningVirtualMachine> = identified_processes
            .into_iter()
            .zip(qmp_statuses)
            .map(|(identified, qmp_status)| {
                let pid = identified.qemu_process.pid;
                let totals = scan.process_table.tree_totals(pid);
                let qmp_run_state = match &qmp_status {
                    QmpStatus::Connected { run_state, .. } => Some(*run_state),
                    QmpStatus::Unreachable => None,
                };
                let run_state = libvirt_states
                    .get(&identified.launch.machine_name)
                    .copied()
                    .filter(|_| identified.origin == VirtualMachineOrigin::LibvirtDomain)
                    .or(qmp_run_state)
                    .unwrap_or(GuestRunState::Unreported);
                RunningVirtualMachine {
                    pid,
                    launch_context: match identified.origin {
                        VirtualMachineOrigin::LibvirtDomain => LaunchContext::Unidentified,
                        VirtualMachineOrigin::SessionUser
                        | VirtualMachineOrigin::NixosTestBuild
                        | VirtualMachineOrigin::OtherAccount(_) => traced_launch_context(pid),
                    },
                    power_control: guest_power_control(&identified, &qmp_status),
                    cpu_load: self.checkpoints_by_pid.load_since_previous(
                        pid,
                        totals.spent_ticks,
                        taken_at,
                    ),
                    resident_memory: totals.resident,
                    started_at: identified.qemu_process.started_at,
                    run_state,
                    origin: identified.origin,
                    launch: identified.launch,
                }
            })
            .collect();
        machines.sort_by_key(|machine| machine.started_at);
        VirtualMachinesReadout {
            machines,
            inactive_domains,
        }
    }
}

#[derive(Debug, Clone, Hash)]
pub struct VirtualMachinesReadoutSource {
    pub system_bus: SystemBus,
}

impl Source for VirtualMachinesReadoutSource {
    type Value = VirtualMachinesReadout;
    type SourceError = ChangeWatchFailure;

    const NAME: &'static str = "Virtual machines";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        push_poll_loop(self)
    }

    fn read_cadence(value: &Self::Value) -> ReadCadence {
        push_poll_cadence::<Self>(value)
    }
}

impl PushPolledSource for VirtualMachinesReadoutSource {
    type PollState = PreparedOnce<VirtualMachineSampler>;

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
        sampler: &mut PreparedOnce<VirtualMachineSampler>,
    ) -> Result<VirtualMachinesReadout, Self::SourceError> {
        let system_bus = &self.system_bus;
        Ok(sampler
            .prepared_with(|| VirtualMachineSampler::new(system_bus.connection.clone()))
            .sample()
            .await)
    }

    fn poll_period(_value: &Self::Value) -> Duration {
        VIRTUAL_MACHINE_POLL_PERIOD
    }
}
