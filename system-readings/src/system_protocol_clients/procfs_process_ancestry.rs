use std::iter;

use procfs::{ProcError, process::Process};
use sottomano_system_ids::{ProcessId, ProcessParent};

#[must_use]
pub fn process_ancestry(pid: ProcessId) -> Vec<ProcessId> {
    iter::successors(Some(pid), |&child_pid| parent_process(child_pid)).collect()
}

pub(crate) fn parent_process(child_pid: ProcessId) -> Option<ProcessId> {
    match Process::try_from(child_pid).and_then(|process| process.stat()) {
        Ok(stat) => match ProcessParent::from(&stat) {
            ProcessParent::Spawned(parent_pid) => Some(parent_pid),
            ProcessParent::Kernel => None,
        },
        Err(ProcError::NotFound(_)) => None,
        Err(stat_failure) => {
            tracing::debug!(process = %child_pid, error = %stat_failure, "process parent unreadable");
            None
        }
    }
}
