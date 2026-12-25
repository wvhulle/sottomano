use std::{collections::BTreeMap, ffi::OsStr, io, path::PathBuf, process::Command};

use serde::Deserialize;
use sottomano_system_ids::ProcessId;

use super::{
    ListedTitle, TerminalWindow, TerminalWindowHandle, TerminalWindowKey,
    child_environment_variable, shell_sessions, terminal_executable,
};
use crate::finished_commands::successful_stdout;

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

fn wezterm_cli_output(wezterm_pid: ProcessId, cli_arguments: &[&str]) -> io::Result<String> {
    let socket = child_environment_variable(wezterm_pid, OsStr::new(SOCKET_VARIABLE))
        .ok_or_else(|| io::Error::other("wezterm exposes no unix socket to its shells"))?;
    successful_stdout(
        CLI_BINARY,
        Command::new(terminal_executable(wezterm_pid)?.with_file_name(CLI_BINARY))
            .env(SOCKET_VARIABLE, socket)
            .args(["cli", "--no-auto-start"])
            .args(cli_arguments)
            .output(),
    )
    .map_err(io::Error::other)
}

fn list_panes(wezterm_pid: ProcessId) -> io::Result<Vec<WeztermPane>> {
    let listing = wezterm_cli_output(wezterm_pid, &["list", "--format", "json"])?;
    Ok(serde_json::from_str(&listing)?)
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
