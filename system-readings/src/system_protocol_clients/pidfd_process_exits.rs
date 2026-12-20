use std::{future::pending, io, os::fd::OwnedFd};

use futures::{Stream, future::select_all, stream};
use rustix::{
    io::Errno,
    process::{Pid, PidfdFlags, pidfd_open},
};
use sottomano_system_ids::ProcessId;
use tokio::{
    io::{Interest, unix::AsyncFd},
    sync::watch,
};

use crate::source_loops::ChangeWatchFailure;

enum ExitWatch {
    Running(AsyncFd<OwnedFd>),
    AlreadyExited,
}

fn exit_watch(process: ProcessId) -> io::Result<ExitWatch> {
    match pidfd_open(Pid::from(process), PidfdFlags::empty()) {
        Ok(exit_descriptor) => {
            unsafe { AsyncFd::register_with_interest(exit_descriptor, Interest::READABLE) }
                .map(ExitWatch::Running)
                .map_err(io::Error::from)
        }
        Err(Errno::SRCH) => Ok(ExitWatch::AlreadyExited),
        Err(open_failure) => Err(io::Error::from(open_failure)),
    }
}

pub async fn first_exit_among(processes: &[ProcessId]) -> io::Result<()> {
    let exit_watches = processes
        .iter()
        .copied()
        .map(exit_watch)
        .collect::<io::Result<Vec<ExitWatch>>>()?;
    let Some(running_descriptors) = exit_watches
        .iter()
        .map(|watch| match watch {
            ExitWatch::Running(exit_descriptor) => Some(exit_descriptor),
            ExitWatch::AlreadyExited => None,
        })
        .collect::<Option<Vec<&AsyncFd<OwnedFd>>>>()
    else {
        return Ok(());
    };
    if running_descriptors.is_empty() {
        return pending().await;
    }
    let (first_readable, _, _) = select_all(
        running_descriptors
            .into_iter()
            .map(|exit_descriptor| Box::pin(exit_descriptor.readable())),
    )
    .await;
    first_readable.map(drop)
}

pub fn exits_of_watched(
    watched_processes: watch::Receiver<Vec<ProcessId>>,
) -> impl Stream<Item = Result<(), ChangeWatchFailure>> + Send {
    stream::unfold(watched_processes, |mut watched_processes| async move {
        loop {
            let watched = watched_processes.borrow_and_update().clone();
            tokio::select! {
                changed = watched_processes.changed() => {
                    if changed.is_err() {
                        return None;
                    }
                }
                exited = first_exit_among(&watched) => {
                    return Some((exited.map_err(ChangeWatchFailure::from), watched_processes));
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use std::{process::Command, time::Duration};

    use sottomano_system_ids::ProcessId;
    use tokio::time::timeout;

    use super::first_exit_among;

    const SHORT_WAIT: Duration = Duration::from_millis(300);

    #[tokio::test]
    async fn an_exiting_child_is_noticed() {
        let mut child = Command::new("sleep")
            .arg("0.1")
            .spawn()
            .expect("sleep is on the test path");
        let child_process = ProcessId::try_from(child.id()).expect("a child has a process id");
        timeout(Duration::from_secs(5), first_exit_among(&[child_process]))
            .await
            .expect("the child exits within five seconds")
            .expect("the child can be watched");
        child.wait().expect("the child is reaped");
    }

    #[tokio::test]
    async fn a_reaped_child_counts_as_exited() {
        let mut child = Command::new("true")
            .spawn()
            .expect("true is on the test path");
        let child_process = ProcessId::try_from(child.id()).expect("a child has a process id");
        child.wait().expect("the child is reaped");
        timeout(SHORT_WAIT, first_exit_among(&[child_process]))
            .await
            .expect("an exited child resolves at once")
            .expect("an exited child is no watch failure");
    }

    #[tokio::test]
    async fn the_running_test_is_not_exited() {
        timeout(SHORT_WAIT, first_exit_among(&[ProcessId::current()]))
            .await
            .expect_err("the running test has not exited");
    }
}
