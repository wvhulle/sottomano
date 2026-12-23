use std::{collections::HashMap, thread, time::Duration};

use futures::Stream;
use procfs::{CurrentSI, KernelStats, process::all_processes};
use sottomano_system_ids::ProcessId;
use uom::si::f64::Ratio;

use crate::{
    PolledSource, ReadCadence, Source,
    blocking_background_work::blocking_poll,
    desktop_windows_apps::process_tree_inspection::{CpuCapacity, binary_name},
    source_loops::poll_loop,
    system_protocol_clients::sysfs_attribute_reads::FileReadError,
};

const CPU_BUSY_PROCESSES_POLLING: Duration = Duration::from_secs(3);

const SAMPLE_GAP: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, PartialEq)]
pub struct CpuBusyProcess {
    pub pid: ProcessId,
    pub name: String,
    pub busy_threads: Ratio,
    pub machine_share: Ratio,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CpuBusyProcesses {
    pub processes: Vec<CpuBusyProcess>,
}

#[derive(Debug, Clone, Hash)]
pub struct CpuBusyProcessesSource;

impl Source for CpuBusyProcessesSource {
    type Value = CpuBusyProcesses;
    type SourceError = FileReadError;

    const NAME: &'static str = "CPU load per process";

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

impl PolledSource for CpuBusyProcessesSource {
    const POLL_PERIOD: Duration = CPU_BUSY_PROCESSES_POLLING;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<CpuBusyProcesses, Self::SourceError> {
        blocking_poll(read_cpu_busy_processes).await
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ProcessIncarnation {
    pub(crate) pid: ProcessId,
    pub(crate) started: u64,
}

fn spent_ticks_by_process() -> Result<HashMap<ProcessIncarnation, u64>, FileReadError> {
    Ok(all_processes()?
        .filter_map(|process_entry| {
            process_entry
                .inspect_err(|listing_failure| {
                    tracing::debug!(error = %listing_failure, "busy processes: skipping unlistable process");
                })
                .ok()
        })
        .filter_map(|process| {
            process
                .stat()
                .inspect_err(|stat_failure| {
                    tracing::debug!(process = process.pid(), error = %stat_failure, "busy processes: cannot read stat of process");
                })
                .ok()
        })
        .map(|stat| {
            (
                ProcessIncarnation {
                    pid: ProcessId::from(&stat),
                    started: stat.starttime,
                },
                stat.utime + stat.stime,
            )
        })
        .collect())
}

fn read_cpu_busy_processes() -> Result<CpuBusyProcesses, FileReadError> {
    let logical_cpu_count = KernelStats::current()?.cpu_time.len() as u64;
    let one_thread_capacity = CpuCapacity::one_core();
    let all_cpus_capacity = CpuCapacity::from(logical_cpu_count);
    let earlier = spent_ticks_by_process()?;
    thread::sleep(SAMPLE_GAP);
    let mut processes: Vec<CpuBusyProcess> = all_processes()?
        .filter_map(|process_entry| {
            process_entry
                .inspect_err(|listing_failure| {
                    tracing::debug!(error = %listing_failure, "busy processes: skipping unlistable process");
                })
                .ok()
        })
        .filter_map(|process| {
            let stat = process
                .stat()
                .inspect_err(|stat_failure| {
                    tracing::debug!(process = process.pid(), error = %stat_failure, "busy processes: cannot read stat of process");
                })
                .ok()?;
            let incarnation = ProcessIncarnation {
                pid: ProcessId::from(&stat),
                started: stat.starttime,
            };
            let spent = (stat.utime + stat.stime)
                .checked_sub(*earlier.get(&incarnation)?)
                .expect("the cpu time of one process incarnation never decreases");
            (spent > 0).then(|| CpuBusyProcess {
                pid: ProcessId::from(&stat),
                name: binary_name(&process).unwrap_or(stat.comm),
                busy_threads: one_thread_capacity.busy_fraction(spent, SAMPLE_GAP),
                machine_share: all_cpus_capacity.busy_fraction(spent, SAMPLE_GAP),
            })
        })
        .collect();
    processes.sort_by(|first, second| {
        second
            .busy_threads
            .value
            .total_cmp(&first.busy_threads.value)
    });
    Ok(CpuBusyProcesses { processes })
}
