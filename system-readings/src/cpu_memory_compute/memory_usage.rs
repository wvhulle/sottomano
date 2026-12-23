use std::{cmp::Reverse, time::Duration};

use bytesize::ByteSize;
use futures::Stream;
use procfs::{Current, Meminfo, WithCurrentSystemInfo, process::all_processes};
use sottomano_system_ids::ProcessId;

use crate::{
    PolledSource, ReadCadence, Source,
    blocking_background_work::blocking_poll,
    desktop_windows_apps::process_tree_inspection::binary_name,
    source_loops::poll_loop,
    system_protocol_clients::sysfs_attribute_reads::{FileReadError, KernelReportError},
};

const MEMORY_PROCESSES_POLLING: Duration = Duration::from_secs(3);

const MEMORY_POLLING: Duration = Duration::from_secs(5);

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

#[derive(Debug, Clone, Hash)]
pub struct MemorySource;

impl Source for MemorySource {
    type Value = Memory;
    type SourceError = FileReadError;

    const NAME: &'static str = "RAM";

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

impl PolledSource for MemorySource {
    const POLL_PERIOD: Duration = MEMORY_POLLING;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<Memory, Self::SourceError> {
        blocking_poll(read_meminfo).await
    }
}

pub(super) fn read_meminfo() -> Result<Memory, FileReadError> {
    let info = Meminfo::current()?;
    let available = info
        .mem_available
        .ok_or(KernelReportError::MemAvailableMissing)?;
    let used = info
        .mem_total
        .checked_sub(available)
        .ok_or(KernelReportError::AvailableAboveTotal)?;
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

#[derive(Debug, Clone, Hash)]
pub struct MemoryProcessesSource;

impl Source for MemoryProcessesSource {
    type Value = MemoryProcesses;
    type SourceError = FileReadError;

    const NAME: &'static str = "Resident memory";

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

impl PolledSource for MemoryProcessesSource {
    const POLL_PERIOD: Duration = MEMORY_PROCESSES_POLLING;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<MemoryProcesses, Self::SourceError> {
        blocking_poll(read_memory_processes).await
    }
}

fn read_memory_processes() -> Result<MemoryProcesses, FileReadError> {
    let mut processes: Vec<MemoryProcess> = all_processes()?
        .filter_map(|process_entry| {
            process_entry
                .inspect_err(|listing_failure| {
                    tracing::debug!(error = %listing_failure, "memory usage: skipping unlistable process");
                })
                .ok()
        })
        .filter_map(|process| {
            let stat = process
                .stat()
                .inspect_err(|stat_failure| {
                    tracing::debug!(process = process.pid(), error = %stat_failure, "memory usage: cannot read stat of process");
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
