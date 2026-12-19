use std::{
    collections::{HashMap, HashSet},
    hash::Hash,
    time::Instant,
};

use bytesize::ByteSize;
use procfs::{
    WithCurrentSystemInfo,
    process::{Stat, all_processes},
};
use sottomano_ctl::system_ids::{ProcessId, ProcessParent};
use uom::si::f64::Ratio;

use crate::desktop_windows_apps::process_tree_inspection::CpuCapacity;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ProcessSample {
    pub pid: ProcessId,
    pub parent: ProcessParent,
    pub spent_ticks: u64,
    pub resident: ByteSize,
}

impl From<&Stat> for ProcessSample {
    fn from(stat: &Stat) -> Self {
        let reaped_children_ticks =
            stat.cutime.max(0).unsigned_abs() + stat.cstime.max(0).unsigned_abs();
        Self {
            pid: ProcessId::from(stat),
            parent: ProcessParent::from(stat),
            spent_ticks: stat.utime + stat.stime + reaped_children_ticks,
            resident: ByteSize::b(stat.rss_bytes().get()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct ProcessTreeTotals {
    pub spent_ticks: u64,
    pub resident: ByteSize,
}

#[derive(Default)]
pub(crate) struct ProcessTable {
    samples_by_pid: HashMap<ProcessId, ProcessSample>,
    children_by_pid: HashMap<ProcessId, Vec<ProcessId>>,
    pids_by_command_name: HashMap<String, Vec<ProcessId>>,
}

impl FromIterator<ProcessSample> for ProcessTable {
    fn from_iter<Samples: IntoIterator<Item = ProcessSample>>(samples: Samples) -> Self {
        let samples_by_pid: HashMap<ProcessId, ProcessSample> = samples
            .into_iter()
            .map(|sample| (sample.pid, sample))
            .collect();
        let children_by_pid = samples_by_pid.values().fold(
            HashMap::<ProcessId, Vec<ProcessId>>::new(),
            |mut children_by_pid, sample| {
                if let ProcessParent::Spawned(parent_pid) = sample.parent {
                    children_by_pid
                        .entry(parent_pid)
                        .or_default()
                        .push(sample.pid);
                }
                children_by_pid
            },
        );
        Self {
            samples_by_pid,
            children_by_pid,
            pids_by_command_name: HashMap::new(),
        }
    }
}

impl ProcessTable {
    pub fn read_current() -> Option<Self> {
        let stats: Vec<Stat> = all_processes()
            .inspect_err(|listing_failure| {
                tracing::warn!(error = %listing_failure, "process tree: cannot list /proc");
            })
            .ok()?
            .filter_map(|listed_process| {
                listed_process
                    .and_then(|process| process.stat())
                    .inspect_err(|stat_failure| {
                        tracing::debug!(error = %stat_failure, "process tree: process vanished");
                    })
                    .ok()
            })
            .collect();
        let pids_by_command_name = stats.iter().fold(
            HashMap::<String, Vec<ProcessId>>::new(),
            |mut pids_by_command_name, stat| {
                pids_by_command_name
                    .entry(stat.comm.clone())
                    .or_default()
                    .push(ProcessId::from(stat));
                pids_by_command_name
            },
        );
        Some(Self {
            pids_by_command_name,
            ..stats.iter().map(ProcessSample::from).collect()
        })
    }

    pub fn pids_named(&self, command_name: &str) -> &[ProcessId] {
        self.pids_by_command_name
            .get(command_name)
            .map_or(&[], Vec::as_slice)
    }

    pub fn tree_totals(&self, root_pid: ProcessId) -> ProcessTreeTotals {
        self.forest_totals([root_pid])
    }

    pub fn forest_totals(
        &self,
        root_pids: impl IntoIterator<Item = ProcessId>,
    ) -> ProcessTreeTotals {
        let mut visited_pids = HashSet::new();
        let mut pending_pids: Vec<ProcessId> = root_pids.into_iter().collect();
        let mut totals = ProcessTreeTotals::default();
        while let Some(pid) = pending_pids.pop() {
            if !visited_pids.insert(pid) {
                continue;
            }
            if let Some(sample) = self.samples_by_pid.get(&pid) {
                totals.spent_ticks += sample.spent_ticks;
                totals.resident += sample.resident;
            }
            if let Some(children) = self.children_by_pid.get(&pid) {
                pending_pids.extend(children);
            }
        }
        totals
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProcessTreeCpuLoad {
    AwaitingSecondSample,
    BusyShare(Ratio),
}

#[must_use]
pub fn total_cpu_load(loads: impl Iterator<Item = ProcessTreeCpuLoad>) -> ProcessTreeCpuLoad {
    loads.fold(
        ProcessTreeCpuLoad::AwaitingSecondSample,
        |total, load| match (total, load) {
            (ProcessTreeCpuLoad::BusyShare(first), ProcessTreeCpuLoad::BusyShare(second)) => {
                ProcessTreeCpuLoad::BusyShare(first + second)
            }
            (
                known @ ProcessTreeCpuLoad::BusyShare(_),
                ProcessTreeCpuLoad::AwaitingSecondSample,
            ) => known,
            (ProcessTreeCpuLoad::AwaitingSecondSample, other) => other,
        },
    )
}

pub(crate) struct CpuTickCheckpoint {
    spent_ticks: u64,
    taken_at: Instant,
}

pub(crate) struct CpuTickCheckpoints<CheckpointKey> {
    capacity: CpuCapacity,
    pub(crate) checkpoints_by_key: HashMap<CheckpointKey, CpuTickCheckpoint>,
}

impl<CheckpointKey> Default for CpuTickCheckpoints<CheckpointKey> {
    fn default() -> Self {
        Self::with_capacity(CpuCapacity::one_core())
    }
}

impl<CheckpointKey> CpuTickCheckpoints<CheckpointKey> {
    pub(crate) fn with_capacity(capacity: CpuCapacity) -> Self {
        Self {
            capacity,
            checkpoints_by_key: HashMap::new(),
        }
    }
}

impl<CheckpointKey: Eq + Hash> CpuTickCheckpoints<CheckpointKey> {
    #[expect(
        clippy::disallowed_methods,
        reason = "a process tree's tick total drops when descendants exit, which reads as no load"
    )]
    pub(crate) fn load_since_previous(
        &mut self,
        checkpoint_key: CheckpointKey,
        spent_ticks: u64,
        taken_at: Instant,
    ) -> ProcessTreeCpuLoad {
        let cpu_load = self.checkpoints_by_key.get(&checkpoint_key).map_or(
            ProcessTreeCpuLoad::AwaitingSecondSample,
            |checkpoint| {
                ProcessTreeCpuLoad::BusyShare(
                    self.capacity.busy_fraction(
                        spent_ticks.saturating_sub(checkpoint.spent_ticks),
                        taken_at
                            .checked_duration_since(checkpoint.taken_at)
                            .expect("checkpoints are taken in order"),
                    ),
                )
            },
        );
        self.checkpoints_by_key.insert(
            checkpoint_key,
            CpuTickCheckpoint {
                spent_ticks,
                taken_at,
            },
        );
        cpu_load
    }

    pub(crate) fn retain_keys(&mut self, mut keeps_key: impl FnMut(&CheckpointKey) -> bool) {
        self.checkpoints_by_key
            .retain(|checkpoint_key, _| keeps_key(checkpoint_key));
    }

    pub(crate) fn clear(&mut self) {
        self.checkpoints_by_key.clear();
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    fn sample(
        pid: ProcessId,
        parent_pid: ProcessId,
        spent_ticks: u64,
        resident_bytes: u64,
    ) -> ProcessSample {
        ProcessSample {
            pid,
            parent: ProcessParent::Spawned(parent_pid),
            spent_ticks,
            resident: ByteSize::b(resident_bytes),
        }
    }

    #[test]
    fn a_reaped_child_keeps_its_ticks_through_the_parent() {
        let before = ProcessTable::from_iter([
            sample(ProcessId::known(10), ProcessId::known(1), 5, 100),
            sample(ProcessId::known(11), ProcessId::known(10), 40, 200),
        ]);
        let after = ProcessTable::from_iter([sample(
            ProcessId::known(10),
            ProcessId::known(1),
            5 + 40,
            100,
        )]);
        assert!(
            after.tree_totals(ProcessId::known(10)).spent_ticks
                >= before.tree_totals(ProcessId::known(10)).spent_ticks
        );
    }

    #[test]
    fn overlapping_roots_count_each_process_once() {
        let table = ProcessTable::from_iter([
            sample(ProcessId::known(10), ProcessId::known(1), 5, 100),
            sample(ProcessId::known(11), ProcessId::known(10), 7, 200),
            sample(ProcessId::known(30), ProcessId::known(1), 3, 1000),
        ]);
        assert_eq!(
            table.forest_totals([10, 11, 30].map(ProcessId::known)),
            ProcessTreeTotals {
                spent_ticks: 15,
                resident: ByteSize::b(1300),
            }
        );
    }
}
