use std::{
    cmp::Reverse,
    time::{Duration, Instant},
};

use bytesize::ByteSize;
use futures::Stream;
use procfs::{Current, Meminfo, page_size, process::all_processes, vmstat};

use crate::{
    SnapshotFetch, SnapshotSource,
    cpu_memory_compute::memory_usage::{MEMINFO, PROC},
    delivery_cadence_drivers::{DeliveryCadence, PeriodicPolling},
    desktop_windows_apps::process_tree_inspection::binary_name,
    system_protocol_clients::sysfs_attribute_reads::FileReadError,
};

const SWAPPED_PROCESSES_POLLING: PeriodicPolling = PeriodicPolling::every(Duration::from_secs(3));

const SWAP_ACTIVITY_POLLING: PeriodicPolling = PeriodicPolling::every(Duration::from_secs(2));

const VMSTAT: &str = "/proc/vmstat";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Swap {
    NotConfigured,
    Configured { used: ByteSize, total: ByteSize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwapActivity {
    pub swap: Swap,
    pub paged_in_per_second: ByteSize,
    pub paged_out_per_second: ByteSize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SwappedPageCounters {
    sampled_at: Instant,
    pages_in: u64,
    pages_out: u64,
}

impl SnapshotSource for SwapActivity {
    type Error = FileReadError;
    type StreamInputs = ();

    const NAME: &'static str = "Swap";

    fn snapshot_stream((): Self::StreamInputs) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        SWAP_ACTIVITY_POLLING.blocking_poll_deliveries_carrying(
            || None,
            |previous_counters| read_swap_activity(previous_counters, Instant::now()),
        )
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::PeriodicPolling(SWAP_ACTIVITY_POLLING)
    }
}

fn read_swap_activity(
    previous: &mut Option<SwappedPageCounters>,
    now: Instant,
) -> Result<SwapActivity, FileReadError> {
    let info = Meminfo::current().map_err(|_| FileReadError::Unreadable(MEMINFO.to_owned()))?;
    let swap = if info.swap_total == 0 {
        Swap::NotConfigured
    } else {
        Swap::Configured {
            used: ByteSize::b(info.swap_total.checked_sub(info.swap_free).ok_or_else(|| {
                FileReadError::Unparsable(format!("{MEMINFO} SwapFree above SwapTotal"))
            })?),
            total: ByteSize::b(info.swap_total),
        }
    };
    let counters = vmstat().map_err(|_| FileReadError::Unreadable(VMSTAT.to_owned()))?;
    let page_counter = |field: &str| {
        let pages = counters
            .get(field)
            .ok_or_else(|| FileReadError::Unparsable(format!("{VMSTAT} field {field}")))?;
        u64::try_from(*pages).map_err(|conversion_failure| {
            FileReadError::Unparsable(format!(
                "{VMSTAT} field {field} = {pages}: {conversion_failure}"
            ))
        })
    };
    let current = SwappedPageCounters {
        sampled_at: now,
        pages_in: page_counter("pswpin")?,
        pages_out: page_counter("pswpout")?,
    };
    let (paged_in_per_second, paged_out_per_second) = previous
        .map_or((ByteSize::b(0), ByteSize::b(0)), |earlier| {
            paging_rates(earlier, current, page_size())
        });
    *previous = Some(current);
    Ok(SwapActivity {
        swap,
        paged_in_per_second,
        paged_out_per_second,
    })
}

fn paging_rates(
    earlier: SwappedPageCounters,
    later: SwappedPageCounters,
    page_bytes: u64,
) -> (ByteSize, ByteSize) {
    let elapsed_seconds = later
        .sampled_at
        .checked_duration_since(earlier.sampled_at)
        .expect("the earlier paging counters were sampled first")
        .as_secs_f64();
    if elapsed_seconds <= 0.0 {
        return (ByteSize::b(0), ByteSize::b(0));
    }
    let bytes_per_second = |pages_before: u64, pages_after: u64| {
        let swapped_bytes = pages_after
            .checked_sub(pages_before)
            .expect("the cumulative swap page counters never decrease")
            * page_bytes;
        ByteSize::b((swapped_bytes as f64 / elapsed_seconds) as u64)
    };
    (
        bytes_per_second(earlier.pages_in, later.pages_in),
        bytes_per_second(earlier.pages_out, later.pages_out),
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwappedProcess {
    pub pid: i32,
    pub name: String,
    pub swapped: ByteSize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwappedProcesses {
    pub processes: Vec<SwappedProcess>,
}

impl SnapshotSource for SwappedProcesses {
    type Error = FileReadError;
    type StreamInputs = ();

    const NAME: &'static str = "Swapped processes";

    fn snapshot_stream((): Self::StreamInputs) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        SWAPPED_PROCESSES_POLLING.blocking_poll_deliveries(read_swapped_processes)
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::PeriodicPolling(SWAPPED_PROCESSES_POLLING)
    }
}

fn read_swapped_processes() -> Result<SwappedProcesses, FileReadError> {
    let mut processes: Vec<SwappedProcess> = all_processes()
        .map_err(|_| FileReadError::Unreadable(PROC.to_owned()))?
        .filter_map(|process_entry| {
            process_entry
                .inspect_err(|listing_failure| {
                    tracing::debug!(
                        "swapped processes: skipping unlistable process: {listing_failure}"
                    );
                })
                .ok()
        })
        .filter_map(|process| {
            let status = process
                .status()
                .inspect_err(|status_failure| {
                    tracing::debug!(
                        "swapped processes: cannot read status of process {}: {status_failure}",
                        process.pid()
                    );
                })
                .ok()?;
            let swapped = ByteSize::kib(status.vmswap.filter(|kibibytes| *kibibytes > 0)?);
            Some(SwappedProcess {
                pid: status.pid,
                name: binary_name(&process).unwrap_or(status.name),
                swapped,
            })
        })
        .collect();
    processes.sort_by_key(|process| Reverse(process.swapped));
    Ok(SwappedProcesses { processes })
}
