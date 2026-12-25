use std::{
    collections::BTreeMap, ffi::OsStr, io, os::unix::ffi::OsStrExt, path::PathBuf, process::Command,
};

use procfs::process::Process as Proc;
use serde::Deserialize;
use sottomano_system_ids::ProcessId;

use super::{
    ListedTitle, TerminalWindow, TerminalWindowHandle, TerminalWindowKey, child_pids,
    shell_sessions,
};

pub(super) const WEZTERM_APP_ID: &str = "org.wezfurlong.wezterm";

const SOCKET_VARIABLE: &str = "WEZTERM_UNIX_SOCKET";
const CLI_BINARY: &str = "wezterm";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize)]
#[serde(transparent)]
pub struct WeztermWindowId(u64);

#[derive(Debug, Deserialize)]
struct WeztermPane {
    pane_id: u64,
    window_id: WeztermWindowId,
    title: String,
    window_title: String,
    is_active: bool,
    tty_name: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ShownWeztermPane {
    wezterm_window: WeztermWindowId,
    pty_path: PathBuf,
    title: String,
    window_ptys: Vec<PathBuf>,
}

fn shown_panes(panes: Vec<WeztermPane>) -> Vec<ShownWeztermPane> {
    let by_window = panes.into_iter().fold(
        BTreeMap::<WeztermWindowId, Vec<WeztermPane>>::new(),
        |mut by_window, pane| {
            by_window.entry(pane.window_id).or_default().push(pane);
            by_window
        },
    );
    by_window
        .into_iter()
        .filter_map(|(wezterm_window, window_panes)| {
            let window_ptys = window_panes
                .iter()
                .filter_map(|pane| pane.tty_name.clone())
                .collect();
            let mut shown = window_panes
                .into_iter()
                .filter(|pane| pane.is_active && pane.title == pane.window_title);
            let shown_pane = shown.next()?;
            if shown.next().is_some() {
                return None;
            }
            Some(ShownWeztermPane {
                wezterm_window,
                pty_path: shown_pane.tty_name?,
                title: shown_pane.title,
                window_ptys,
            })
        })
        .collect()
}

fn wezterm_socket_path(wezterm_pid: ProcessId) -> Option<PathBuf> {
    child_pids(wezterm_pid).into_iter().find_map(|child| {
        let environment = Proc::try_from(child)
            .and_then(|child_process| child_process.environ())
            .inspect_err(|environ_failure| {
                tracing::debug!(%wezterm_pid, %child, error = %environ_failure, "wezterm: environment of child");
            })
            .ok()?;
        let socket = environment.get(OsStr::new(SOCKET_VARIABLE))?;
        Some(PathBuf::from(OsStr::from_bytes(socket.as_bytes())))
    })
}

fn wezterm_cli_output(wezterm_pid: ProcessId, cli_arguments: &[&str]) -> io::Result<Vec<u8>> {
    let gui_binary = Proc::try_from(wezterm_pid)
        .map_err(io::Error::other)?
        .exe()
        .map_err(io::Error::other)?;
    let cli_binary = gui_binary.with_file_name(CLI_BINARY);
    let socket = wezterm_socket_path(wezterm_pid)
        .ok_or_else(|| io::Error::other("wezterm exposes no unix socket to its shells"))?;
    let finished = Command::new(cli_binary)
        .env(SOCKET_VARIABLE, socket)
        .args(["cli", "--no-auto-start"])
        .args(cli_arguments)
        .output()?;
    if !finished.status.success() {
        return Err(io::Error::other(
            String::from_utf8(finished.stderr).map_err(io::Error::other)?,
        ));
    }
    Ok(finished.stdout)
}

fn list_panes(wezterm_pid: ProcessId) -> io::Result<Vec<WeztermPane>> {
    let listing = wezterm_cli_output(wezterm_pid, &["list", "--format", "json"])?;
    Ok(serde_json::from_slice(&listing)?)
}

pub(super) fn activate_pane_running(
    wezterm_pid: ProcessId,
    shell_pid: ProcessId,
) -> io::Result<()> {
    let shell_pty = shell_sessions(wezterm_pid)
        .into_iter()
        .find(|session| session.shell_pid == shell_pid)
        .map(|session| session.pty_path)
        .ok_or_else(|| io::Error::other(format!("shell {shell_pid} runs in no wezterm pane")))?;
    let pane = list_panes(wezterm_pid)?
        .into_iter()
        .find(|pane| pane.tty_name.as_ref() == Some(&shell_pty))
        .ok_or_else(|| {
            io::Error::other(format!("no wezterm pane shows {}", shell_pty.display()))
        })?;
    wezterm_cli_output(
        wezterm_pid,
        &["activate-pane", "--pane-id", &pane.pane_id.to_string()],
    )
    .map(drop)
}

pub(super) fn terminal_windows(wezterm_pid: ProcessId) -> io::Result<Vec<TerminalWindow>> {
    let panes = list_panes(wezterm_pid)?;
    let sessions = shell_sessions(wezterm_pid);
    Ok(shown_panes(panes)
        .into_iter()
        .filter_map(|shown_pane| {
            let session = sessions
                .iter()
                .find(|session| session.pty_path == shown_pane.pty_path)?;
            Some(TerminalWindow {
                key: TerminalWindowKey {
                    process: wezterm_pid,
                    terminal_window: TerminalWindowHandle::Wezterm(shown_pane.wezterm_window),
                },
                listed_title: ListedTitle::Known(shown_pane.title),
                shown_pid: session.shell_pid,
                pids: sessions
                    .iter()
                    .filter(|window_session| {
                        shown_pane.window_ptys.contains(&window_session.pty_path)
                    })
                    .map(|window_session| window_session.shell_pid)
                    .collect(),
            })
        })
        .collect())
}
