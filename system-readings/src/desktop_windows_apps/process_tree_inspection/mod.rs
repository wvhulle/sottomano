use std::{
    collections::{HashMap, HashSet},
    ops::Add,
    time::{Duration, Instant},
};

use bytesize::ByteSize;
use procfs::{
    Current, Uptime, WithCurrentSystemInfo,
    process::{Process as Proc, Stat, all_processes},
    ticks_per_second,
};
use sottomano_system_ids::{ProcessId, ProcessParent};
use tokio::{task::spawn_blocking, time::sleep};
use uom::si::{f64::Ratio, ratio::ratio};

use crate::{
    PolledSource, Source, SourcePresence, blocking_background_work::Panicked,
    non_empty_text::non_empty,
};

const PROCESS_POLLING: Duration = SCAN_INTERVAL;

mod launched_process_facts;
#[cfg(test)]
mod process_tree_pruning_tests;

use futures::Stream;
pub use launched_process_facts::{
    CgroupScope, Inspection, InspectionSource, Launch, LaunchBinary, Watched, launch,
};

use crate::{ReadCadence, source_loops::poll_loop};

const SCAN_INTERVAL: Duration = Duration::from_secs(1);
const SAMPLE_WINDOW: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Panicked(Panicked),
    #[error("process {pid} exited")]
    Exited { pid: ProcessId },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Process {
    pub pid: ProcessId,
    pub parent: ProcessParent,
    pub name: String,
    pub memory: ByteSize,
    pub cpu: Ratio,
    pub threads: u64,
    pub uptime: Duration,
    pub children: Vec<Process>,
}

impl Process {
    pub fn count(&self) -> usize {
        1 + self.children.iter().map(Process::count).sum::<usize>()
    }

    pub fn cpu_total(&self) -> Ratio {
        self.children
            .iter()
            .map(Process::cpu_total)
            .fold(self.cpu, Add::add)
    }

    #[must_use]
    pub fn pruned_to(&self, kept: &[ProcessId]) -> Self {
        Self {
            pid: self.pid,
            parent: self.parent,
            name: self.name.clone(),
            memory: self.memory,
            cpu: self.cpu,
            threads: self.threads,
            uptime: self.uptime,
            children: self
                .children
                .iter()
                .filter(|child| child.keeps_any(kept))
                .map(|child| {
                    if kept.contains(&child.pid) {
                        child.clone()
                    } else {
                        child.pruned_to(kept)
                    }
                })
                .collect(),
        }
    }

    #[must_use]
    pub fn without_named(&self, hidden_name: &str) -> Self {
        Self {
            pid: self.pid,
            parent: self.parent,
            name: self.name.clone(),
            memory: self.memory,
            cpu: self.cpu,
            threads: self.threads,
            uptime: self.uptime,
            children: self
                .children
                .iter()
                .filter(|child| child.name != hidden_name)
                .map(|child| child.without_named(hidden_name))
                .collect(),
        }
    }

    fn keeps_any(&self, kept: &[ProcessId]) -> bool {
        kept.contains(&self.pid) || self.children.iter().any(|child| child.keeps_any(kept))
    }

    fn born(stat: &Stat, booted: f64) -> Duration {
        let started = started_seconds(stat);
        Duration::try_from_secs_f64(booted - started).unwrap_or_else(|negative_age| {
            tracing::debug!(pid = %stat.pid, %booted, %negative_age, "process tree: process started after boot time");
            Duration::ZERO
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Forest {
    roots: Vec<Process>,
}

impl Forest {
    #[must_use]
    pub fn subtree(&self, pid: ProcessId) -> Option<&Process> {
        self.roots.iter().find_map(|root| descend(root, pid))
    }
}

fn descend(node: &Process, pid: ProcessId) -> Option<&Process> {
    if node.pid == pid {
        return Some(node);
    }
    node.children.iter().find_map(|child| descend(child, pid))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Incarnation {
    pid: ProcessId,
    started: u64,
}

impl From<&Stat> for Incarnation {
    fn from(stat: &Stat) -> Self {
        Self {
            pid: ProcessId::from(stat),
            started: stat.starttime,
        }
    }
}

#[derive(Debug)]
struct CpuSamples {
    taken: Instant,
    ticks: HashMap<Incarnation, u64>,
}

impl CpuSamples {
    fn none_yet() -> Self {
        Self {
            taken: Instant::now(),
            ticks: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct CpuCapacity {
    ticks_per_second: u64,
}

impl CpuCapacity {
    pub(crate) fn one_core() -> Self {
        Self::from(1)
    }

    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn busy_fraction(self, busy_ticks: u64, over: Duration) -> Ratio {
        let available = self.ticks_per_second as f64 * over.as_secs_f64();
        let fraction = if available > 0.0 {
            busy_ticks as f64 / available
        } else {
            0.0
        };
        Ratio::new::<ratio>(fraction)
    }
}

impl From<u64> for CpuCapacity {
    fn from(logical_cpus: u64) -> Self {
        Self {
            ticks_per_second: ticks_per_second() * logical_cpus,
        }
    }
}

struct CpuWindow<'samples> {
    previous: &'samples CpuSamples,
    elapsed: Duration,
    capacity: CpuCapacity,
}

impl CpuWindow<'_> {
    fn busy_fraction(&self, incarnation: Incarnation, ticks: u64, uptime: Duration) -> Ratio {
        match self.previous.ticks.get(&incarnation) {
            Some(before) => self.capacity.busy_fraction(
                ticks
                    .checked_sub(*before)
                    .expect("the kernel counts a process's cpu ticks monotonically"),
                self.elapsed,
            ),
            None => self.capacity.busy_fraction(ticks, uptime),
        }
    }
}

struct Sampled {
    forest: Forest,
    samples: CpuSamples,
}

fn sample(previous: &CpuSamples, capacity: CpuCapacity) -> Sampled {
    let mut samples = CpuSamples::none_yet();
    let window = CpuWindow {
        previous,
        elapsed: samples
            .taken
            .checked_duration_since(previous.taken)
            .expect("the previous cpu sample was taken earlier"),
        capacity,
    };
    let forest = forest(&window, &mut samples);
    Sampled { forest, samples }
}

fn forest(window: &CpuWindow, samples: &mut CpuSamples) -> Forest {
    let Some(booted) = booted() else {
        return Forest::default();
    };
    let processes = match all_processes() {
        Ok(processes) => processes,
        Err(listing_failure) => {
            tracing::warn!(error = %listing_failure, "process tree: cannot list /proc");
            return Forest::default();
        }
    };
    let running: Vec<Process> = processes
        .filter_map(|process_entry| {
            process_entry
                .inspect_err(|entry_failure| {
                    tracing::debug!(error = %entry_failure, "process tree: /proc entry vanished");
                })
                .ok()
        })
        .filter_map(|process| {
            let stat = process
                .stat()
                .inspect_err(|stat_failure| {
                    tracing::debug!(pid = %process.pid, error = %stat_failure, "process tree: stat");
                })
                .ok()?;
            let incarnation = Incarnation::from(&stat);
            let ticks = stat.utime + stat.stime;
            samples.ticks.insert(incarnation, ticks);
            let uptime = Process::born(&stat, booted);
            let cpu = window.busy_fraction(incarnation, ticks, uptime);
            Some(Process {
                pid: ProcessId::from(&stat),
                parent: ProcessParent::from(&stat),
                memory: ByteSize::b(stat.rss_bytes().get()),
                cpu,
                threads: u64::try_from(stat.num_threads)
                    .expect("the kernel never reports a negative thread count"),
                uptime,
                name: binary_name(&process).unwrap_or(stat.comm),
                children: Vec::new(),
            })
        })
        .collect();
    let live: HashSet<ProcessId> = running.iter().map(|node| node.pid).collect();
    let mut brood = by_parent(running);
    let orphaned: Vec<ProcessParent> = brood
        .keys()
        .copied()
        .filter(|parent| match parent {
            ProcessParent::Spawned(parent_pid) => !live.contains(parent_pid),
            ProcessParent::Kernel => true,
        })
        .collect();
    let mut roots = Vec::new();
    for parent in orphaned {
        for node in brood.remove(&parent).unwrap_or_default() {
            roots.push(graft(node, &mut brood));
        }
    }
    Forest { roots }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProcessSource {
    pub watched: Watched,
}

impl Source for ProcessSource {
    type Value = Process;
    type SourceError = Error;

    const NAME: &'static str = "Process";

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

impl PolledSource for ProcessSource {
    const POLL_PERIOD: Duration = PROCESS_POLLING;

    type PollState = ();

    #[expect(
        clippy::disallowed_methods,
        reason = "CPU use is the difference between two scans a fixed window apart inside one read"
    )]
    async fn poll(&self, _poll_state: &mut ()) -> Result<Process, Self::SourceError> {
        let pid = self.watched.pid;
        let capacity = CpuCapacity::one_core();
        let scan = |samples: CpuSamples| spawn_blocking(move || sample(&samples, capacity));
        let first = scan(CpuSamples::none_yet())
            .await
            .map_err(|_| Error::Panicked(Panicked))?;
        sleep(SAMPLE_WINDOW).await;
        let Sampled { forest, .. } = scan(first.samples)
            .await
            .map_err(|_| Error::Panicked(Panicked))?;
        forest.subtree(pid).cloned().ok_or(Error::Exited { pid })
    }
}

fn by_parent(nodes: impl IntoIterator<Item = Process>) -> HashMap<ProcessParent, Vec<Process>> {
    let mut brood: HashMap<ProcessParent, Vec<Process>> = HashMap::new();
    for node in nodes
        .into_iter()
        .filter(|node| node.parent != ProcessParent::Spawned(node.pid))
    {
        brood.entry(node.parent).or_default().push(node);
    }
    for siblings in brood.values_mut() {
        siblings.sort_unstable_by_key(|node| node.pid);
    }
    brood
}

fn graft(mut node: Process, brood: &mut HashMap<ProcessParent, Vec<Process>>) -> Process {
    node.children = brood
        .remove(&ProcessParent::Spawned(node.pid))
        .unwrap_or_default()
        .into_iter()
        .map(|child| graft(child, brood))
        .collect();
    node
}

#[must_use]
pub fn binary_name(process: &Proc) -> Option<String> {
    let exe = process
        .exe()
        .inspect_err(|exe_failure| {
            tracing::debug!(pid = %process.pid, error = %exe_failure, "process name: exe");
        })
        .ok()?;
    non_empty(exe.file_name()?.to_str()?.to_owned())
}

fn booted() -> Option<f64> {
    Uptime::current()
        .inspect_err(|uptime_failure| {
            tracing::warn!(error = %uptime_failure, "process tree: cannot read uptime");
        })
        .ok()
        .map(|uptime| uptime.uptime)
}

#[allow(clippy::cast_precision_loss)]
fn started_seconds(stat: &Stat) -> f64 {
    stat.starttime as f64 / ticks_per_second() as f64
}

impl From<Error> for SourcePresence {
    fn from(_failure: Error) -> Self {
        SourcePresence::Present
    }
}
