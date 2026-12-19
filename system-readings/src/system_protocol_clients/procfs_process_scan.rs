use std::{
    fs,
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use procfs::{CurrentSI, KernelStats, process::all_processes, ticks_per_second};
use sottomano_ctl::system_ids::{ProcessId, ProcessParent, UserId};

use crate::system_protocol_clients::procfs_process_tree::{ProcessSample, ProcessTable};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessOwner {
    User(UserId),
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScannedProcess {
    pub pid: ProcessId,
    pub parent: ProcessParent,
    pub owner: ProcessOwner,
    pub command_name: String,
    pub command_line: Vec<String>,
    pub started_at: SystemTime,
}

#[derive(Default)]
pub(crate) struct ProcessScan {
    pub matched_processes: Vec<ScannedProcess>,
    pub all_processes: Vec<ScannedProcess>,
    pub process_table: ProcessTable,
}

fn boot_time() -> SystemTime {
    KernelStats::current().map_or_else(
        |stats_failure| {
            tracing::warn!("process scan: boot time unreadable: {stats_failure}");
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
pub fn program_stem(command_line: &[String]) -> Option<&str> {
    let program_path = command_line.first()?;
    let file_name = Path::new(program_path)
        .file_name()
        .and_then(|file_name| file_name.to_str())
        .unwrap_or(program_path);
    let unwrapped = file_name.trim_start_matches('.');
    Some(unwrapped.strip_suffix("-wrapped").unwrap_or(unwrapped))
}

#[must_use]
pub(crate) fn scan_processes(matches: impl Fn(&ScannedProcess) -> bool) -> Option<ProcessScan> {
    let processes = all_processes()
        .inspect_err(|listing_failure| {
            tracing::warn!("process scan: cannot list /proc: {listing_failure}");
        })
        .ok()?;
    let boot_time = boot_time();
    let mut process_samples = Vec::new();
    let mut matched_processes = Vec::new();
    let mut scanned_processes = Vec::new();
    for listed_process in processes {
        let process = match listed_process {
            Ok(process) => process,
            Err(entry_failure) => {
                tracing::debug!("process scan: unreadable /proc entry: {entry_failure}");
                continue;
            }
        };
        let stat = match process.stat() {
            Ok(stat) => stat,
            Err(stat_failure) => {
                tracing::debug!(
                    "process scan: stat of {} unreadable: {stat_failure}",
                    process.pid
                );
                continue;
            }
        };
        process_samples.push(ProcessSample::from(&stat));
        let scanned = ScannedProcess {
            pid: ProcessId::from(&stat),
            parent: ProcessParent::from(&stat),
            owner: match process.uid().map(UserId::try_from) {
                Ok(Ok(owner)) => ProcessOwner::User(owner),
                Ok(Err(not_a_user)) => {
                    tracing::debug!(process = stat.pid, error = %not_a_user, "process scan: owner is no user");
                    ProcessOwner::Unreadable
                }
                Err(uid_failure) => {
                    tracing::debug!(process = stat.pid, error = %uid_failure, "process scan: owner unreadable");
                    ProcessOwner::Unreadable
                }
            },
            command_name: stat.comm.clone(),
            command_line: process.cmdline().unwrap_or_else(|cmdline_failure| {
                tracing::debug!(
                    "process scan: command line of {} unreadable: {cmdline_failure}",
                    stat.pid
                );
                Vec::new()
            }),
            started_at: started_after_boot(boot_time, stat.starttime),
        };
        if matches(&scanned) {
            matched_processes.push(scanned.clone());
        }
        scanned_processes.push(scanned);
    }
    Some(ProcessScan {
        matched_processes,
        all_processes: scanned_processes,
        process_table: ProcessTable::from_iter(process_samples),
    })
}

#[must_use]
pub fn readable_text(path: &Path) -> Option<String> {
    fs::read_to_string(path)
        .inspect_err(|read_failure| {
            tracing::warn!("cannot read {}: {read_failure}", path.display());
        })
        .ok()
}
