use std::{cmp::Reverse, time::Duration};

use bytesize::ByteSize;
use procfs::{Current, Meminfo, WithCurrentSystemInfo, process::all_processes};
use sottomano_ctl::system_ids::ProcessId;

use crate::{
    PolledSource, Source, blocking_background_work::blocking_poll,
    desktop_windows_apps::process_tree_inspection::binary_name,
    system_protocol_clients::sysfs_attribute_reads::FileReadError,
};

const MEMORY_PROCESSES_POLLING: Duration = Duration::from_secs(3);

const MEMORY_POLLING: Duration = Duration::from_secs(5);

pub(super) const MEMINFO: &str = "/proc/meminfo";
pub(super) const PROC: &str = "/proc";

#[derive(Debug, Clone, PartialEq)]
pub struct Memory {
    pub used: ByteSize,
    pub total: ByteSize,
}

impl Memory {
    #[must_use]
    pub fn percent(&self) -> i64 {
        ((self.used.as_u64() as f64 * 100.0) / self.total.as_u64() as f64).round() as i64
    }
}

impl Source for Memory {
    type SourceError = FileReadError;
    type SourceInputs = ();

    const NAME: &'static str = "RAM";
}

impl PolledSource for Memory {
    const POLL_PERIOD: Duration = MEMORY_POLLING;

    type PollState = ();

    async fn poll(
        (): &Self::SourceInputs,
        _poll_state: &mut (),
    ) -> Result<Self, Self::SourceError> {
        blocking_poll(read_meminfo).await
    }
}

pub(super) fn read_meminfo() -> Result<Memory, FileReadError> {
    let info = Meminfo::current().map_err(|_| FileReadError::Unreadable(MEMINFO.to_owned()))?;
    let available = info
        .mem_available
        .ok_or_else(|| FileReadError::Unparsable(format!("{MEMINFO} field MemAvailable")))?;
    let used = info.mem_total.checked_sub(available).ok_or_else(|| {
        FileReadError::Unparsable(format!("{MEMINFO} MemAvailable above MemTotal"))
    })?;
    Ok(Memory {
        used: ByteSize::b(used),
        total: ByteSize::b(info.mem_total),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryProcess {
    pub pid: ProcessId,
    pub name: String,
    pub resident: ByteSize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryProcesses {
    pub processes: Vec<MemoryProcess>,
}

impl Source for MemoryProcesses {
    type SourceError = FileReadError;
    type SourceInputs = ();

    const NAME: &'static str = "Resident memory";
}

impl PolledSource for MemoryProcesses {
    const POLL_PERIOD: Duration = MEMORY_PROCESSES_POLLING;

    type PollState = ();

    async fn poll(
        (): &Self::SourceInputs,
        _poll_state: &mut (),
    ) -> Result<Self, Self::SourceError> {
        blocking_poll(read_memory_processes).await
    }
}

fn read_memory_processes() -> Result<MemoryProcesses, FileReadError> {
    let mut processes: Vec<MemoryProcess> = all_processes()
        .map_err(|_| FileReadError::Unreadable(PROC.to_owned()))?
        .filter_map(|process_entry| {
            process_entry
                .inspect_err(|listing_failure| {
                    tracing::debug!("memory usage: skipping unlistable process: {listing_failure}");
                })
                .ok()
        })
        .filter_map(|process| {
            let stat = process
                .stat()
                .inspect_err(|stat_failure| {
                    tracing::debug!(
                        "memory usage: cannot read stat of process {}: {stat_failure}",
                        process.pid()
                    );
                })
                .ok()?;
            let resident = ByteSize::b(stat.rss_bytes().get());
            (resident.as_u64() > 0).then(|| MemoryProcess {
                pid: ProcessId::from(&stat),
                name: binary_name(&process).unwrap_or(stat.comm),
                resident,
            })
        })
        .collect();
    processes.sort_by_key(|process| Reverse(process.resident));
    Ok(MemoryProcesses { processes })
}
