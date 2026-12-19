use std::{
    ffi::OsStr,
    io::{self, Read, Write},
    os::unix::{ffi::OsStrExt, net::UnixStream},
    path::{Path, PathBuf},
};

use procfs::process::Process as Proc;
use serde::{Deserialize, Serialize};
use sottomano_ctl::system_ids::ProcessId;

use super::{
    KittyWindowId, ListedTitle, TerminalWindow, TerminalWindowHandle, TerminalWindowKey,
    pty_shells::child_pids,
};

const FRAME_START: &[u8] = b"\x1bP@kitty-cmd";
const FRAME_END: &[u8] = b"\x1b\\";
const PROTOCOL_VERSION: [u32; 3] = [0, 48, 2];
const LISTEN_ON_VARIABLE: &str = "KITTY_LISTEN_ON";
const KITTY_PID_VARIABLE: &str = "KITTY_PID";
const UNIX_SCHEME: &[u8] = b"unix:";

pub fn kitty_socket_path(kitty_pid: ProcessId) -> Option<PathBuf> {
    child_pids(kitty_pid)
        .into_iter()
        .filter_map(|child| {
            Proc::try_from(child)
                .and_then(|child_process| child_process.environ())
                .inspect_err(|environ_failure| {
                    tracing::debug!(
                        "kitty {kitty_pid}: environment of child {child}: {environ_failure}"
                    );
                })
                .ok()
        })
        .find_map(|environment| {
            let spawned_by = environment.get(OsStr::new(KITTY_PID_VARIABLE))?;
            if spawned_by.as_bytes() != kitty_pid.to_string().as_bytes() {
                return None;
            }
            let listen_on = environment.get(OsStr::new(LISTEN_ON_VARIABLE))?;
            let path = listen_on.as_bytes().strip_prefix(UNIX_SCHEME)?;
            Some(PathBuf::from(OsStr::from_bytes(path)))
        })
}

pub fn list(socket: &Path, kitty_pid: ProcessId) -> io::Result<Vec<TerminalWindow>> {
    let reply = exchange(socket, "ls", NoPayload {})?;
    let listing = reply
        .data
        .ok_or_else(|| io::Error::other("kitty ls replied without data"))?;
    let os_windows: Vec<OsWindow> = serde_json::from_str(&listing)?;
    Ok(os_windows
        .into_iter()
        .filter_map(|os_window| os_window.terminal_window(kitty_pid))
        .collect())
}

pub fn launch_os_window(socket: &Path, cwd: &Path) -> io::Result<()> {
    exchange(
        socket,
        "launch",
        LaunchPayload {
            r#type: "os-window",
            cwd,
        },
    )
    .map(drop)
}

pub fn focus_window_running(socket: &Path, shell_pid: ProcessId) -> io::Result<()> {
    exchange(
        socket,
        "focus-window",
        FocusPayload {
            r#match: format!("pid:{shell_pid}"),
        },
    )
    .map(drop)
}

#[derive(Serialize)]
struct FocusPayload {
    r#match: String,
}

#[derive(Serialize)]
struct NoPayload {}

#[derive(Serialize)]
struct LaunchPayload<'launch> {
    r#type: &'launch str,
    cwd: &'launch Path,
}

#[derive(Serialize)]
struct Command<'command, P> {
    cmd: &'command str,
    version: [u32; 3],
    no_response: bool,
    payload: P,
}

#[derive(Deserialize)]
struct Reply {
    ok: bool,
    data: Option<String>,
    error: Option<String>,
}

fn exchange(socket: &Path, cmd: &str, payload: impl Serialize) -> io::Result<Reply> {
    let mut stream = UnixStream::connect(socket)?;
    let command = Command {
        cmd,
        version: PROTOCOL_VERSION,
        no_response: false,
        payload,
    };
    let mut frame = FRAME_START.to_vec();
    frame.extend(serde_json::to_vec(&command)?);
    frame.extend(FRAME_END);
    stream.write_all(&frame)?;
    let mut received = Vec::new();
    let mut chunk = [0; 16 * 1024];
    while !received.ends_with(FRAME_END) {
        let read = stream.read(&mut chunk)?;
        if read == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        received.extend_from_slice(&chunk[..read]);
    }
    let body = received
        .strip_prefix(FRAME_START)
        .and_then(|framed| framed.strip_suffix(FRAME_END))
        .ok_or_else(|| io::Error::other("kitty reply is not a kitty-cmd frame"))?;
    let reply: Reply = serde_json::from_slice(body)?;
    if reply.ok {
        Ok(reply)
    } else {
        Err(io::Error::other(reply.error.unwrap_or_default()))
    }
}

#[derive(Deserialize)]
struct OsWindow {
    id: KittyWindowId,
    tabs: Vec<Tab>,
}

#[derive(Deserialize)]
struct Tab {
    is_active: bool,
    windows: Vec<KittyWindow>,
}

#[derive(Deserialize)]
struct KittyWindow {
    pid: ProcessId,
    title: String,
    is_active: bool,
}

impl OsWindow {
    fn terminal_window(self, kitty_pid: ProcessId) -> Option<TerminalWindow> {
        let shown = self
            .tabs
            .iter()
            .find(|tab| tab.is_active)?
            .windows
            .iter()
            .find(|window| window.is_active)?;
        Some(TerminalWindow {
            key: TerminalWindowKey {
                process: kitty_pid,
                terminal_window: TerminalWindowHandle::Kitty(self.id),
            },
            listed_title: ListedTitle::Known(shown.title.clone()),
            shown_pid: shown.pid,
            pids: self
                .tabs
                .iter()
                .flat_map(|tab| tab.windows.iter().map(|window| window.pid))
                .collect(),
        })
    }
}
