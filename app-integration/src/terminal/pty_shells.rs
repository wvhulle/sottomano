use std::{fmt, ops::RangeInclusive, path::PathBuf};

use procfs::process::Process as Proc;
use rustix::{fs::stat as file_status, process::getuid};
use sottomano_ctl::system_ids::{ProcessId, ProcessParent, UserId};

use super::{ListedTitle, TerminalWindow, TerminalWindowHandle, TerminalWindowKey};

const PTY_MAJOR_NUMBERS: RangeInclusive<i32> = 136..=143;
const PTY_MINOR_COUNT: i32 = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellSession {
    pub shell_pid: ProcessId,
    pub pty_path: PathBuf,
    pub pty_number: PseudoTerminalNumber,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PseudoTerminalNumber(u32);

impl fmt::Display for PseudoTerminalNumber {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

fn pseudo_terminal_number(tty_major: i32, tty_minor: i32) -> Option<PseudoTerminalNumber> {
    if !PTY_MAJOR_NUMBERS.contains(&tty_major) {
        return None;
    }
    Some(PseudoTerminalNumber(
        u32::try_from((tty_major - PTY_MAJOR_NUMBERS.start()) * PTY_MINOR_COUNT + tty_minor)
            .expect("pty major is in range and tty minor is non-negative"),
    ))
}

pub fn child_pids(process: ProcessId) -> Vec<ProcessId> {
    let tasks = match Proc::try_from(process).and_then(|parent| parent.tasks()) {
        Ok(tasks) => tasks,
        Err(tasks_failure) => {
            tracing::debug!("terminal {process}: cannot list threads: {tasks_failure}");
            return Vec::new();
        }
    };
    tasks
        .filter_map(|task_entry| {
            task_entry
                .inspect_err(|task_failure| {
                    tracing::debug!("terminal {process}: thread vanished: {task_failure}");
                })
                .ok()
        })
        .filter_map(|task| {
            task.children()
                .inspect_err(|children_failure| {
                    tracing::debug!(
                        "terminal {process}: children of thread {}: {children_failure}",
                        task.tid
                    );
                })
                .ok()
        })
        .flatten()
        .map(|child| ProcessId::try_from(child).expect("the kernel lists positive child ids"))
        .collect()
}

pub fn shell_sessions(terminal_pid: ProcessId) -> Vec<ShellSession> {
    let our_uid = UserId::from(getuid());
    child_pids(terminal_pid)
        .into_iter()
        .filter_map(|child| read_shell_session(child, terminal_pid, our_uid))
        .collect()
}

fn read_shell_session(
    pid: ProcessId,
    terminal_pid: ProcessId,
    our_uid: UserId,
) -> Option<ShellSession> {
    let process = Proc::try_from(pid)
        .inspect_err(|open_failure| tracing::debug!("shell session {pid}: {open_failure}"))
        .ok()?;
    let stat = process
        .stat()
        .inspect_err(|stat_failure| tracing::debug!("shell session {pid}: stat: {stat_failure}"))
        .ok()?;
    if ProcessParent::from(&stat) != ProcessParent::Spawned(terminal_pid)
        || ProcessId::try_from(stat.session) != Ok(pid)
    {
        return None;
    }
    let (tty_major, tty_minor) = stat.tty_nr();
    let pty_number = pseudo_terminal_number(tty_major, tty_minor)?;
    let pty_path = PathBuf::from(format!("/dev/pts/{pty_number}"));
    let pty_status = file_status(&pty_path)
        .inspect_err(|status_failure| {
            tracing::debug!(
                "shell session {pid}: {}: {status_failure}",
                pty_path.display()
            );
        })
        .ok()?;
    if UserId::try_from(pty_status.st_uid) != Ok(our_uid) {
        return None;
    }
    Some(ShellSession {
        shell_pid: pid,
        pty_path,
        pty_number,
    })
}

pub fn terminal_windows(
    terminal_pid: ProcessId,
    compositor_window_count: usize,
) -> Vec<TerminalWindow> {
    let sessions = shell_sessions(terminal_pid);
    if sessions.len() != compositor_window_count {
        tracing::debug!(
            "terminal {terminal_pid} runs {} shells in {compositor_window_count} windows, so tabs \
             hide some",
            sessions.len()
        );
        return Vec::new();
    }
    sessions
        .into_iter()
        .map(|session| TerminalWindow {
            key: TerminalWindowKey {
                process: terminal_pid,
                terminal_window: TerminalWindowHandle::PseudoTerminal(session.pty_number),
            },
            listed_title: ListedTitle::Unknown,
            shown_pid: session.shell_pid,
            pids: vec![session.shell_pid],
        })
        .collect()
}
