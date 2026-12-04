use std::{
    collections::BTreeMap, ffi::OsStr, io, os::unix::ffi::OsStrExt, path::PathBuf, process::Command,
};

use procfs::process::Process as Proc;
use serde::Deserialize;

use super::{
    TerminalLabelSource, TerminalWindow, TerminalWindowKey, TitleProbeTarget,
    pty_shell_sessions::{child_pids, shell_sessions},
};

const SOCKET_VARIABLE: &str = "WEZTERM_UNIX_SOCKET";
const CLI_BINARY: &str = "wezterm";

#[derive(Debug, Deserialize)]
struct WeztermPane {
    window_id: u64,
    title: String,
    window_title: String,
    is_active: bool,
    tty_name: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ShownWeztermPane {
    wezterm_window: u64,
    pty_path: PathBuf,
    title: String,
    window_ptys: Vec<PathBuf>,
}

fn shown_panes(panes: Vec<WeztermPane>) -> Vec<ShownWeztermPane> {
    let by_window = panes.into_iter().fold(
        BTreeMap::<u64, Vec<WeztermPane>>::new(),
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

fn wezterm_socket_path(wezterm_pid: i32) -> Option<PathBuf> {
    child_pids(wezterm_pid).into_iter().find_map(|child| {
        let environment = Proc::new(child)
            .and_then(|child_process| child_process.environ())
            .inspect_err(|environ_failure| {
                tracing::debug!(
                    "wezterm {wezterm_pid}: environment of child {child}: {environ_failure}"
                );
            })
            .ok()?;
        let socket = environment.get(OsStr::new(SOCKET_VARIABLE))?;
        Some(PathBuf::from(OsStr::from_bytes(socket.as_bytes())))
    })
}

fn list_panes(wezterm_pid: i32) -> io::Result<Vec<WeztermPane>> {
    let gui_binary = Proc::new(wezterm_pid)
        .map_err(io::Error::other)?
        .exe()
        .map_err(io::Error::other)?;
    let cli_binary = gui_binary.with_file_name(CLI_BINARY);
    let socket = wezterm_socket_path(wezterm_pid)
        .ok_or_else(|| io::Error::other("wezterm exposes no unix socket to its shells"))?;
    let listing = Command::new(cli_binary)
        .env(SOCKET_VARIABLE, socket)
        .args(["cli", "--no-auto-start", "list", "--format", "json"])
        .output()?;
    if !listing.status.success() {
        return Err(io::Error::other(
            String::from_utf8(listing.stderr).map_err(io::Error::other)?,
        ));
    }
    Ok(serde_json::from_slice(&listing.stdout)?)
}

pub fn terminal_windows(wezterm_pid: i32) -> io::Result<Vec<TerminalWindow>> {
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
                    terminal_window: shown_pane.wezterm_window,
                },
                probe_target: TitleProbeTarget::WeztermPane {
                    pty_path: shown_pane.pty_path,
                    title: shown_pane.title,
                },
                shown_pid: session.shell_pid,
                pids: sessions
                    .iter()
                    .filter(|window_session| {
                        shown_pane.window_ptys.contains(&window_session.pty_path)
                    })
                    .map(|window_session| window_session.shell_pid)
                    .collect(),
                label_source: TerminalLabelSource::ShellSession(session.clone()),
            })
        })
        .collect())
}
