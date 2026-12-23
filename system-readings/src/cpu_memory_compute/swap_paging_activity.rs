use std::{
    cmp::Reverse,
    time::{Duration, Instant},
};

use bytesize::ByteSize;
use futures::Stream;
use procfs::{Current, Meminfo, page_size, process::all_processes, vmstat};
use sottomano_system_ids::ProcessId;

use crate::{
    PolledSource, ReadCadence, Source,
    blocking_background_work::{blocking_poll, blocking_poll_carrying},
    desktop_windows_apps::process_tree_inspection::binary_name,
    source_loops::poll_loop,
    system_protocol_clients::sysfs_attribute_reads::{
        FileReadError, KernelReportError, VmstatCounter,
    },
};

const SWAPPED_PROCESSES_POLLING: Duration = Duration::from_secs(3);

const SWAP_ACTIVITY_POLLING: Duration = Duration::from_secs(2);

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

#[derive(Debug, Clone, Hash)]
pub struct SwapActivitySource;

impl Source for SwapActivitySource {
    type Value = SwapActivity;
    type SourceError = FileReadError;

    const NAME: &'static str = "Swap";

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

impl PolledSource for SwapActivitySource {
    const POLL_PERIOD: Duration = SWAP_ACTIVITY_POLLING;

    type PollState = Option<SwappedPageCounters>;

    async fn poll(
        &self,
        previous_counters: &mut Option<SwappedPageCounters>,
    ) -> Result<SwapActivity, Self::SourceError> {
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
    let info = Meminfo::current()?;
    let swap = if info.swap_total == 0 {
        Swap::NotConfigured
    } else {
        Swap::Configured {
            used: ByteSize::b(
                info.swap_total
                    .checked_sub(info.swap_free)
                    .ok_or(KernelReportError::SwapFreeAboveTotal)?,
            ),
            total: ByteSize::b(info.swap_total),
        }
    };
    let counters = vmstat()?;
    let page_counter = |counter: VmstatCounter| {
        let pages = counters
            .get(counter.field_name())
            .ok_or(KernelReportError::VmstatCounterMissing(counter))?;
        u64::try_from(*pages).map_err(|_| KernelReportError::VmstatCounterNegative(counter))
    };
    let current = SwappedPageCounters {
        sampled_at: now,
        pages_in: page_counter(VmstatCounter::PagesSwappedIn)?,
        pages_out: page_counter(VmstatCounter::PagesSwappedOut)?,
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

#[derive(Debug, Clone, Hash)]
pub struct SwappedProcessesSource;

impl Source for SwappedProcessesSource {
    type Value = SwappedProcesses;
    type SourceError = FileReadError;

    const NAME: &'static str = "Swapped processes";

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

impl PolledSource for SwappedProcessesSource {
    const POLL_PERIOD: Duration = SWAPPED_PROCESSES_POLLING;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<SwappedProcesses, Self::SourceError> {
        blocking_poll(read_swapped_processes).await
    }
}

fn read_swapped_processes() -> Result<SwappedProcesses, FileReadError> {
    let mut processes: Vec<SwappedProcess> = all_processes()?
        .filter_map(|process_entry| {
            process_entry
                .inspect_err(|listing_failure| {
                    tracing::debug!(error = %listing_failure, "swapped processes: skipping unlistable process");
                })
                .ok()
        })
        .filter_map(|process| {
            let status = process
                .status()
                .inspect_err(|status_failure| {
                    tracing::debug!(process = process.pid(), error = %status_failure, "swapped processes: cannot read status of process");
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
