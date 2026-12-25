pub mod alacritty;
pub mod foot;
pub mod ghostty;
pub mod kitty;
pub mod wezterm;

use std::{
    ffi::{OsStr, OsString},
    fmt, io,
    ops::RangeInclusive,
    path::{Path, PathBuf},
    process::Command,
};

use procfs::process::{FDInfo, FDTarget, Process as Proc};
use rustix::{
    fs::{makedev, stat as file_status},
    process::getuid,
};
use sottomano_system_ids::{ProcessId, ProcessParent, UserId};
use sottomano_toml_config::output_windows::{TerminalAgentUse, WindowAgentsConfig};

use self::{
    alacritty::{ALACRITTY_APP_ID, ALACRITTY_PROGRAM},
    foot::{FOOT_APP_ID, FOOT_PROGRAM},
    ghostty::{GHOSTTY_APP_ID, GHOSTTY_PROGRAM},
    kitty::{KITTY_APP_ID, KittyWindowId},
    wezterm::{WEZTERM_APP_ID, WeztermWindowId},
};

const PTY_MAJOR_NUMBERS: RangeInclusive<i32> = 136..=143;
const PTY_MINOR_COUNT: i32 = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TerminalWindowHandle {
    Kitty(KittyWindowId),
    Wezterm(WeztermWindowId),
    PseudoTerminal(PseudoTerminalNumber),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TerminalWindowKey {
    pub process: ProcessId,
    pub terminal_window: TerminalWindowHandle,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListedTitle {
    Known(String),
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalWindow {
    pub key: TerminalWindowKey,
    pub listed_title: ListedTitle,
    pub shown_pid: ProcessId,
    pub pids: Vec<ProcessId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowOpening {
    JoinedRunningTerminal,
    NeedsNewProcess,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PtyShellApp {
    Alacritty,
    Foot,
    Ghostty,
}

impl PtyShellApp {
    #[must_use]
    pub fn installed_program(self, terminal_pid: ProcessId) -> PathBuf {
        let program_on_path = PathBuf::from(match self {
            PtyShellApp::Alacritty => ALACRITTY_PROGRAM,
            PtyShellApp::Foot => FOOT_PROGRAM,
            PtyShellApp::Ghostty => GHOSTTY_PROGRAM,
        });
        match terminal_executable(terminal_pid) {
            Ok(running_executable) if running_executable.is_file() => running_executable,
            Ok(_) => program_on_path,
            Err(executable_failure) => {
                tracing::warn!(%terminal_pid, error = %executable_failure, "terminal executable unreadable");
                program_on_path
            }
        }
    }

    pub fn open_window(
        self,
        terminal_pid: ProcessId,
        working_directory: &Path,
    ) -> io::Result<WindowOpening> {
        match self {
            PtyShellApp::Alacritty => alacritty::open_window(terminal_pid, working_directory),
            PtyShellApp::Foot => foot::open_window(terminal_pid, working_directory),
            PtyShellApp::Ghostty => ghostty::open_window(terminal_pid, working_directory),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalAgent {
    KittyRemoteControl,
    WeztermCli,
    PtyShells(PtyShellApp),
}

impl TerminalAgent {
    #[must_use]
    pub fn serving(app_id: &str, agents: &WindowAgentsConfig) -> Option<Self> {
        match app_id {
            KITTY_APP_ID if agents.kitty == TerminalAgentUse::Enabled => {
                Some(TerminalAgent::KittyRemoteControl)
            }
            WEZTERM_APP_ID if agents.wezterm == TerminalAgentUse::Enabled => {
                Some(TerminalAgent::WeztermCli)
            }
            ALACRITTY_APP_ID if agents.pty_shells == TerminalAgentUse::Enabled => {
                Some(TerminalAgent::PtyShells(PtyShellApp::Alacritty))
            }
            FOOT_APP_ID if agents.pty_shells == TerminalAgentUse::Enabled => {
                Some(TerminalAgent::PtyShells(PtyShellApp::Foot))
            }
            GHOSTTY_APP_ID if agents.pty_shells == TerminalAgentUse::Enabled => {
                Some(TerminalAgent::PtyShells(PtyShellApp::Ghostty))
            }
            _ => None,
        }
    }

    pub fn windows_of_process(
        self,
        process: ProcessId,
        compositor_window_count: usize,
    ) -> io::Result<Vec<TerminalWindow>> {
        match self {
            TerminalAgent::KittyRemoteControl => kitty::terminal_windows(process),
            TerminalAgent::WeztermCli => wezterm::terminal_windows(process),
            TerminalAgent::PtyShells(_) => Ok(pty_shell_windows(process, compositor_window_count)),
        }
    }
}

pub fn focus_terminal_pane(
    app_id: &str,
    terminal_pid: ProcessId,
    shell_pid: ProcessId,
) -> io::Result<()> {
    match app_id {
        KITTY_APP_ID => kitty::focus_window_running(terminal_pid, shell_pid),
        WEZTERM_APP_ID => wezterm::activate_pane_running(terminal_pid, shell_pid),
        _ => Ok(()),
    }
}

fn terminal_executable(terminal_pid: ProcessId) -> io::Result<PathBuf> {
    Proc::try_from(terminal_pid)
        .and_then(|terminal| terminal.exe())
        .map_err(io::Error::other)
}

fn child_environment_variable(terminal_pid: ProcessId, variable: &OsStr) -> Option<OsString> {
    child_pids(terminal_pid).into_iter().find_map(|child| {
        Proc::try_from(child)
            .and_then(|child_process| child_process.environ())
            .inspect_err(|environ_failure| {
                tracing::debug!(%terminal_pid, %child, error = %environ_failure, "terminal: environment of child");
            })
            .ok()?
            .remove(variable)
    })
}

fn cli_output(command: &mut Command) -> io::Result<Vec<u8>> {
    let finished = command.output()?;
    if !finished.status.success() {
        return Err(io::Error::other(
            String::from_utf8(finished.stderr).map_err(io::Error::other)?,
        ));
    }
    Ok(finished.stdout)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ShellSession {
    shell_pid: ProcessId,
    pty_path: PathBuf,
    pty_number: PseudoTerminalNumber,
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

fn child_pids(process: ProcessId) -> Vec<ProcessId> {
    let tasks = match Proc::try_from(process).and_then(|parent| parent.tasks()) {
        Ok(tasks) => tasks,
        Err(tasks_failure) => {
            tracing::debug!(%process, error = %tasks_failure, "terminal: cannot list threads");
            return Vec::new();
        }
    };
    tasks
        .filter_map(|task_entry| {
            task_entry
                .inspect_err(|task_failure| {
                    tracing::debug!(%process, error = %task_failure, "terminal: thread vanished");
                })
                .ok()
        })
        .filter_map(|task| {
            task.children()
                .inspect_err(|children_failure| {
                    tracing::debug!(%process, tid = %task.tid, error = %children_failure, "terminal: children of thread");
                })
                .ok()
        })
        .flatten()
        .map(|child| ProcessId::try_from(child).expect("the kernel lists positive child ids"))
        .collect()
}

fn shell_sessions(terminal_pid: ProcessId) -> Vec<ShellSession> {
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
        .inspect_err(|open_failure| tracing::debug!(%pid, error = %open_failure, "shell session"))
        .ok()?;
    let stat = process
        .stat()
        .inspect_err(
            |stat_failure| tracing::debug!(%pid, error = %stat_failure, "shell session: stat"),
        )
        .ok()?;
    if ProcessParent::from(&stat) != ProcessParent::Spawned(terminal_pid)
        || ProcessId::try_from(stat.session) != Ok(pid)
    {
        return None;
    }
    let (tty_major, tty_minor) = stat.tty_nr();
    let pty_number = pseudo_terminal_number(tty_major, tty_minor)?;
    let pty_path = match process.fd_from_fd(0) {
        Ok(FDInfo {
            target: FDTarget::Path(standard_input),
            ..
        }) => standard_input,
        Ok(_) => return None,
        Err(descriptor_failure) => {
            tracing::debug!(%pid, error = %descriptor_failure, "shell session: standard input unreadable");
            return None;
        }
    };
    let pty_status = file_status(&pty_path)
        .inspect_err(|status_failure| {
            tracing::debug!(%pid, pty_path = %pty_path.display(), error = %status_failure, "shell session");
        })
        .ok()?;
    let session_terminal = makedev(
        u32::try_from(tty_major).expect("pty majors are positive"),
        u32::try_from(tty_minor).expect("tty minors are non-negative"),
    );
    if pty_status.st_rdev != session_terminal || UserId::try_from(pty_status.st_uid) != Ok(our_uid)
    {
        return None;
    }
    Some(ShellSession {
        shell_pid: pid,
        pty_path,
        pty_number,
    })
}

fn pty_shell_windows(
    terminal_pid: ProcessId,
    compositor_window_count: usize,
) -> Vec<TerminalWindow> {
    let sessions = shell_sessions(terminal_pid);
    if sessions.len() != compositor_window_count {
        tracing::debug!(%terminal_pid, shells = sessions.len(), %compositor_window_count, "terminal runs more shells than windows, so tabs hide some");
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
