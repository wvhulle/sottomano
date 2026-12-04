use std::iter;

use procfs::process::Process;

const DEEPEST_ANCESTRY: usize = 64;
const INIT_PROCESS: u32 = 1;

#[must_use]
pub fn process_ancestry(pid: u32) -> Vec<u32> {
    ancestry_through(pid, parent_process)
}

fn parent_process(child_pid: u32) -> Option<u32> {
    let parent_pid = Process::new(child_pid.cast_signed())
        .and_then(|process| process.stat())
        .map(|stat| stat.ppid)
        .inspect_err(|stat_failure| {
            tracing::debug!("process {child_pid}: no parent in procfs: {stat_failure}");
        })
        .ok()?;
    u32::try_from(parent_pid)
        .inspect_err(|_| tracing::debug!("process {child_pid}: negative parent {parent_pid}"))
        .ok()
}

fn ancestry_through(pid: u32, parent_of: impl Fn(u32) -> Option<u32>) -> Vec<u32> {
    iter::successors(Some(pid), |&child_pid| {
        parent_of(child_pid)
            .filter(|&parent_pid| parent_pid > INIT_PROCESS && parent_pid != child_pid)
    })
    .take(DEEPEST_ANCESTRY)
    .collect()
}
