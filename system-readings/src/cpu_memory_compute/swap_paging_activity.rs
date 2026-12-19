use std::{
    cmp::Reverse,
    time::{Duration, Instant},
};

use bytesize::ByteSize;
use procfs::{Current, Meminfo, page_size, process::all_processes, vmstat};
use sottomano_ctl::system_ids::ProcessId;

use crate::{
    PolledSource, Source,
    blocking_background_work::{blocking_poll, blocking_poll_carrying},
    cpu_memory_compute::memory_usage::{MEMINFO, PROC},
    desktop_windows_apps::process_tree_inspection::binary_name,
    system_protocol_clients::sysfs_attribute_reads::FileReadError,
};

const SWAPPED_PROCESSES_POLLING: Duration = Duration::from_secs(3);

const SWAP_ACTIVITY_POLLING: Duration = Duration::from_secs(2);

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
pub struct SwappedPageCounters {
    sampled_at: Instant,
    pages_in: u64,
    pages_out: u64,
}

impl Source for SwapActivity {
    type SourceError = FileReadError;
    type SourceInputs = ();

    const NAME: &'static str = "Swap";
}

impl PolledSource for SwapActivity {
    const POLL_PERIOD: Duration = SWAP_ACTIVITY_POLLING;

    type PollState = Option<SwappedPageCounters>;

    async fn poll(
        (): &Self::SourceInputs,
        previous_counters: &mut Option<SwappedPageCounters>,
    ) -> Result<Self, Self::SourceError> {
        blocking_poll_carrying(previous_counters, |previous_counters| {
            read_swap_activity(previous_counters, Instant::now())
        })
        .await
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
    let rates = previous.map_or(PagingRates::default(), |earlier| {
        paging_rates(earlier, current, page_size())
    });
    *previous = Some(current);
    Ok(SwapActivity {
        swap,
        paged_in_per_second: rates.paged_in_per_second,
        paged_out_per_second: rates.paged_out_per_second,
    })
}

#[derive(Default)]
struct PagingRates {
    paged_in_per_second: ByteSize,
    paged_out_per_second: ByteSize,
}

fn paging_rates(
    earlier: SwappedPageCounters,
    later: SwappedPageCounters,
    page_bytes: u64,
) -> PagingRates {
    let elapsed_seconds = later
        .sampled_at
        .checked_duration_since(earlier.sampled_at)
        .expect("the earlier paging counters were sampled first")
        .as_secs_f64();
    if elapsed_seconds <= 0.0 {
        return PagingRates::default();
    }
    let bytes_per_second = |pages_before: u64, pages_after: u64| {
        let swapped_bytes = pages_after
            .checked_sub(pages_before)
            .expect("the cumulative swap page counters never decrease")
            * page_bytes;
        ByteSize::b((swapped_bytes as f64 / elapsed_seconds) as u64)
    };
    PagingRates {
        paged_in_per_second: bytes_per_second(earlier.pages_in, later.pages_in),
        paged_out_per_second: bytes_per_second(earlier.pages_out, later.pages_out),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwappedProcess {
    pub pid: ProcessId,
    pub name: String,
    pub swapped: ByteSize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwappedProcesses {
    pub processes: Vec<SwappedProcess>,
}

impl Source for SwappedProcesses {
    type SourceError = FileReadError;
    type SourceInputs = ();

    const NAME: &'static str = "Swapped processes";
}

impl PolledSource for SwappedProcesses {
    const POLL_PERIOD: Duration = SWAPPED_PROCESSES_POLLING;

    type PollState = ();

    async fn poll(
        (): &Self::SourceInputs,
        _poll_state: &mut (),
    ) -> Result<Self, Self::SourceError> {
        blocking_poll(read_swapped_processes).await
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
                pid: ProcessId::from(&status),
                name: binary_name(&process).unwrap_or(status.name),
                swapped,
            })
        })
        .collect();
    processes.sort_by_key(|process| Reverse(process.swapped));
    Ok(SwappedProcesses { processes })
}
