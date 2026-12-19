use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use procfs::{CurrentSI, KernelStats, process::all_processes, ticks_per_second};
use sottomano_ctl::system_ids::{ProcessId, UserId};

use crate::{
    qemu_virtual_machines::qemu_command_line_arguments::LaunchedProgram,
    system_protocol_clients::procfs_process_tree::{ProcessSample, ProcessTable},
};

const ACCOUNT_DATABASE_PATH: &str = "/etc/passwd";
const SUBORDINATE_UID_DATABASE_PATH: &str = "/etc/subuid";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ProcessWorkingDirectory {
    Readable(PathBuf),
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct QemuProcess {
    pub pid: ProcessId,
    pub owner_uid: UserId,
    pub command_line: Vec<String>,
    pub started_at: SystemTime,
    pub working_directory: ProcessWorkingDirectory,
}

#[derive(Default)]
pub(crate) struct QemuProcessScan {
    pub qemu_processes: Vec<QemuProcess>,
    pub process_table: ProcessTable,
}

fn boot_time() -> SystemTime {
    KernelStats::current().map_or_else(
        |stats_failure| {
            tracing::warn!("qemu processes: cannot read boot time: {stats_failure}");
            UNIX_EPOCH
        },
        |kernel_stats| UNIX_EPOCH + Duration::from_secs(kernel_stats.btime),
    )
}

#[allow(clippy::cast_precision_loss)]
fn started_after_boot(boot_time: SystemTime, start_ticks: u64) -> SystemTime {
    boot_time + Duration::from_secs_f64(start_ticks as f64 / ticks_per_second() as f64)
}

#[must_use]
pub(crate) fn scanned_qemu_processes() -> QemuProcessScan {
    let processes = match all_processes() {
        Ok(processes) => processes,
        Err(listing_failure) => {
            tracing::warn!("qemu processes: cannot list processes: {listing_failure}");
            return QemuProcessScan::default();
        }
    };
    let boot_time = boot_time();
    let mut process_samples = Vec::new();
    let mut qemu_processes = Vec::new();
    for process_entry in processes {
        let process = match process_entry {
            Ok(process) => process,
            Err(listing_failure) => {
                tracing::debug!("qemu processes: skipping unlistable process: {listing_failure}");
                continue;
            }
        };
        let stat = match process.stat() {
            Ok(stat) => stat,
            Err(stat_failure) => {
                tracing::debug!(
                    "qemu processes: cannot read stat of process {}: {stat_failure}",
                    process.pid()
                );
                continue;
            }
        };
        process_samples.push(ProcessSample::from(&stat));
        let command_line = match process.cmdline() {
            Ok(command_line) => command_line,
            Err(cmdline_failure) => {
                tracing::debug!(
                    "qemu processes: cannot read command line of process {}: {cmdline_failure}",
                    stat.pid
                );
                continue;
            }
        };
        if LaunchedProgram::from(command_line.as_slice()) != LaunchedProgram::QemuEmulator {
            continue;
        }
        let owner_uid = match process.uid().map(UserId::try_from) {
            Ok(Ok(owner_uid)) => owner_uid,
            Ok(Err(not_a_user)) => {
                tracing::debug!(process = %ProcessId::from(&stat), error = %not_a_user, "qemu processes: owner is no user");
                continue;
            }
            Err(uid_failure) => {
                tracing::debug!(
                    "qemu processes: cannot read owner of process {}: {uid_failure}",
                    stat.pid
                );
                continue;
            }
        };
        qemu_processes.push(QemuProcess {
            pid: ProcessId::from(&stat),
            owner_uid,
            command_line,
            started_at: started_after_boot(boot_time, stat.starttime),
            working_directory: process.cwd().map_or(
                ProcessWorkingDirectory::Unreadable,
                ProcessWorkingDirectory::Readable,
            ),
        });
    }
    QemuProcessScan {
        qemu_processes,
        process_table: ProcessTable::from_iter(process_samples),
    }
}

fn account_names_in(account_database: &str) -> HashMap<UserId, String> {
    account_database
        .lines()
        .filter_map(|account_line| {
            let mut account_fields = account_line.split(':');
            let account_name = account_fields.next()?;
            let uid_text = account_fields.nth(1)?;
            let account_uid = uid_text
                .parse()
                .inspect_err(|parse_failure| {
                    tracing::warn!(
                        "qemu processes: invalid uid {uid_text:?} of {account_name} in \
                         {ACCOUNT_DATABASE_PATH}: {parse_failure}"
                    );
                })
                .ok()?;
            Some((account_uid, account_name.to_owned()))
        })
        .collect()
}

#[must_use]
pub(crate) fn account_names_by_uid() -> HashMap<UserId, String> {
    fs::read_to_string(ACCOUNT_DATABASE_PATH).map_or_else(
        |read_failure| {
            tracing::warn!("qemu processes: cannot read {ACCOUNT_DATABASE_PATH}: {read_failure}");
            HashMap::new()
        },
        |account_database| account_names_in(&account_database),
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SubordinateUidRange {
    pub owner_name: String,
    pub first: UserId,
    pub count: u32,
}

impl SubordinateUidRange {
    pub(crate) fn contains(&self, user: UserId) -> bool {
        u32::from(user)
            .checked_sub(u32::from(self.first))
            .is_some_and(|offset| offset < self.count)
    }
}

fn subordinate_ranges_in(subordinate_database: &str) -> Vec<SubordinateUidRange> {
    subordinate_database
        .lines()
        .filter_map(|range_line| {
            let mut range_fields = range_line.split(':');
            let owner_name = range_fields.next()?.to_owned();
            let first_text = range_fields.next()?;
            let count_text = range_fields.next()?;
            let first = first_text
                .parse()
                .inspect_err(|parse_failure| {
                    tracing::warn!(owner = owner_name, field = first_text, error = %parse_failure, "qemu processes: invalid first subordinate uid");
                })
                .ok()?;
            let count = count_text
                .parse()
                .inspect_err(|parse_failure| {
                    tracing::warn!(owner = owner_name, field = count_text, error = %parse_failure, "qemu processes: invalid subordinate uid count");
                })
                .ok()?;
            Some(SubordinateUidRange {
                owner_name,
                first,
                count,
            })
        })
        .collect()
}

#[must_use]
pub(crate) fn subordinate_uid_ranges() -> Vec<SubordinateUidRange> {
    fs::read_to_string(SUBORDINATE_UID_DATABASE_PATH).map_or_else(
        |read_failure| {
            tracing::debug!(
                "qemu processes: cannot read {SUBORDINATE_UID_DATABASE_PATH}: {read_failure}"
            );
            Vec::new()
        },
        |subordinate_database| subordinate_ranges_in(&subordinate_database),
    )
}
