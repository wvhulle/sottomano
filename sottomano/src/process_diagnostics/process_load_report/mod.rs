use std::{
    cmp::Reverse,
    collections::HashMap,
    io, thread,
    time::{Duration, Instant},
};

use procfs::{
    ProcError, ProcResult,
    process::{Process, Task},
};
use rustix::param::clock_ticks_per_second;
use signal_hook::{
    consts::{SIGINT, SIGTERM, SIGUSR1},
    iterator::Signals,
    low_level::emulate_default_handler,
};
use sottomano_surfaces::background_runtime::clock::Clock;

use crate::process_diagnostics::process_load_report::process_memory_status::ProcessMemoryStatus;

mod process_memory_status;

const LISTED_ENTRIES: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct KernelThreadId(i32);

impl From<&Task> for KernelThreadId {
    fn from(task: &Task) -> Self {
        KernelThreadId(task.tid)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ThreadCpuTicks {
    thread_id: KernelThreadId,
    thread_name: String,
    cpu_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ThreadCpuShare {
    thread_name: String,
    spent_ticks: u64,
}

fn read_thread(listed_task: ProcResult<Task>) -> ProcResult<Option<ThreadCpuTicks>> {
    let task = match listed_task {
        Err(ProcError::NotFound(_)) => return Ok(None),
        listed => listed?,
    };
    let stat = match task.stat() {
        Err(ProcError::NotFound(_)) => return Ok(None),
        read => read?,
    };
    Ok(Some(ThreadCpuTicks {
        thread_id: KernelThreadId::from(&task),
        thread_name: stat.comm,
        cpu_ticks: stat.utime + stat.stime,
    }))
}

fn read_thread_cpu_ticks() -> ProcResult<HashMap<KernelThreadId, ThreadCpuTicks>> {
    Process::myself()?
        .tasks()?
        .map(read_thread)
        .filter_map(Result::transpose)
        .map(|thread| thread.map(|thread_ticks| (thread_ticks.thread_id, thread_ticks)))
        .collect()
}

fn spent_ticks_since(current: &ThreadCpuTicks, earlier: &ThreadCpuTicks) -> u64 {
    match current.cpu_ticks.checked_sub(earlier.cpu_ticks) {
        Some(spent_since_earlier) => spent_since_earlier,
        None => current.cpu_ticks,
    }
}

fn busiest_threads(
    previous: &HashMap<KernelThreadId, ThreadCpuTicks>,
    current: &HashMap<KernelThreadId, ThreadCpuTicks>,
) -> Vec<ThreadCpuShare> {
    let ticks_by_name = current.iter().fold(
        HashMap::<&str, u64>::new(),
        |mut ticks_by_name, (thread_id, thread)| {
            *ticks_by_name
                .entry(thread.thread_name.as_str())
                .or_default() += previous.get(thread_id).map_or(thread.cpu_ticks, |earlier| {
                spent_ticks_since(thread, earlier)
            });
            ticks_by_name
        },
    );
    let mut busiest: Vec<ThreadCpuShare> = ticks_by_name
        .into_iter()
        .filter(|(_, spent_ticks)| *spent_ticks > 0)
        .map(|(thread_name, spent_ticks)| ThreadCpuShare {
            thread_name: thread_name.to_owned(),
            spent_ticks,
        })
        .collect();
    busiest.sort_by_key(|share| Reverse(share.spent_ticks));
    busiest.truncate(LISTED_ENTRIES);
    busiest
}

fn percent_of_window(spent_ticks: u64, window: Duration) -> f64 {
    let available_ticks = clock_ticks_per_second() as f64 * window.as_secs_f64();
    spent_ticks as f64 * 100.0 / available_ticks
}

fn report_load(threads: &[ThreadCpuShare], window: Duration) {
    let process_cpu_percent: f64 = threads
        .iter()
        .map(|share| percent_of_window(share.spent_ticks, window))
        .sum();
    let busiest_threads = threads
        .iter()
        .map(|share| {
            format!(
                "{} {:.2}%",
                share.thread_name,
                percent_of_window(share.spent_ticks, window)
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    tracing::debug!(
        window_seconds = format!("{:.1}", window.as_secs_f64()),
        process_cpu_percent = format!("{process_cpu_percent:.2}"),
        busiest_threads,
        "process load"
    );
}

struct LoadWindow {
    started: Instant,
    threads: HashMap<KernelThreadId, ThreadCpuTicks>,
}

impl LoadWindow {
    fn opened() -> ProcResult<Self> {
        Ok(LoadWindow {
            started: Clock::real().instant,
            threads: read_thread_cpu_ticks()?,
        })
    }

    fn report_and_reopen(&mut self) -> ProcResult<()> {
        match Process::myself().and_then(|process| process.status()) {
            Ok(status) => ProcessMemoryStatus::from(&status).report(),
            Err(read_failure) => {
                tracing::warn!(error = %read_failure, "memory reports: reading the process status failed");
            }
        }
        let reopened = LoadWindow::opened()?;
        let window = reopened
            .started
            .checked_duration_since(self.started)
            .expect("the monotonic clock does not run backwards");
        report_load(&busiest_threads(&self.threads, &reopened.threads), window);
        *self = reopened;
        Ok(())
    }
}

pub fn spawn_load_reports(mut after_each_report: impl FnMut() + Send + 'static) -> io::Result<()> {
    let mut signals = Signals::new([SIGUSR1, SIGTERM, SIGINT])?;
    let mut window = LoadWindow::opened().map_err(io::Error::other)?;
    thread::Builder::new()
        .name("load-report".to_string())
        .spawn(move || {
            signals.forever().for_each(|signal| {
                if let Err(read_failure) = window.report_and_reopen() {
                    tracing::warn!(error = %read_failure, "load reports: reading the process threads failed");
                }
                after_each_report();
                if signal != SIGUSR1 {
                    emulate_default_handler(signal)
                        .expect("the default handler of a termination signal can be raised");
                }
            });
        })?;
    Ok(())
}
