mod kitty;
#[cfg(test)]
mod pairing_tests;
pub mod pairing_worker_runs;
mod pty_shells;
pub mod shell_label;
pub mod shell_reports;
mod wezterm;
mod window_pairing;

use std::{
    collections::{HashMap, HashSet},
    io,
    path::Path,
};

use serde::Deserialize;
use sottomano_compositor_model::{
    compositor_ids::WindowId,
    compositor_window_facts::WindowAppId,
    compositor_window_state::{CompositorWindow, CompositorWindowState},
};
use sottomano_ctl::system_ids::ProcessId;
use sottomano_toml_config::output_windows::{TerminalAgentUse, WindowAgentsConfig};
use tokio::task::spawn_blocking;
use window_pairing::Pairing;

use self::pty_shells::PseudoTerminalNumber;

pub const KITTY_APP_ID: &str = "kitty";

const WEZTERM_APP_ID: &str = "org.wezfurlong.wezterm";

const PTY_SHELL_APP_IDS: [&str; 3] = ["foot", "Alacritty", "com.mitchellh.ghostty"];

#[derive(Debug, Clone, PartialEq, Eq)]
struct PairedWindow {
    shown: ProcessId,
    pids: Vec<ProcessId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellHosting {
    HostedIn(WindowId),
    Unhosted,
    AmbiguouslyHosted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalPairing {
    Settled,
    Awaiting,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowProcesses {
    by_window: HashMap<WindowId, PairedWindow>,
    unpairable_windows: HashSet<WindowId>,
}

impl WindowProcesses {
    #[must_use]
    pub fn with_terminal_shells(mut self, window: WindowId, shell_pids: Vec<ProcessId>) -> Self {
        let Some(&shown) = shell_pids.first() else {
            return self;
        };
        self.by_window.insert(
            window,
            PairedWindow {
                shown,
                pids: shell_pids,
            },
        );
        self
    }

    #[must_use]
    pub fn shell_hosting(&self, shell_pid: ProcessId) -> ShellHosting {
        let hosting_windows: Vec<WindowId> = self
            .by_window
            .iter()
            .filter(|(_, paired)| paired.pids.contains(&shell_pid))
            .map(|(&window, _)| window)
            .collect();
        match hosting_windows.as_slice() {
            [] => ShellHosting::Unhosted,
            [window] => ShellHosting::HostedIn(*window),
            _ => ShellHosting::AmbiguouslyHosted,
        }
    }

    #[must_use]
    pub fn window_terminal_pids(&self, window: WindowId) -> Option<&[ProcessId]> {
        self.by_window
            .get(&window)
            .map(|paired| paired.pids.as_slice())
    }

    #[must_use]
    pub fn shown_in(&self, window: WindowId) -> Option<ProcessId> {
        self.by_window.get(&window).map(|paired| paired.shown)
    }

    #[must_use]
    pub fn terminal_pairing(
        &self,
        window: &CompositorWindow,
        agents: &WindowAgentsConfig,
    ) -> TerminalPairing {
        let WindowAppId::Reported(app_id) = &window.app_id else {
            return TerminalPairing::Settled;
        };
        if TerminalAgent::serving(app_id, agents).is_none()
            || self.by_window.contains_key(&window.id)
            || self.unpairable_windows.contains(&window.id)
        {
            TerminalPairing::Settled
        } else {
            TerminalPairing::Awaiting
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(transparent)]
struct KittyWindowId(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize)]
#[serde(transparent)]
struct WeztermWindowId(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum TerminalWindowHandle {
    Kitty(KittyWindowId),
    Wezterm(WeztermWindowId),
    PseudoTerminal(PseudoTerminalNumber),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct TerminalWindowKey {
    process: ProcessId,
    terminal_window: TerminalWindowHandle,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ListedTitle {
    Known(String),
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TerminalWindow {
    key: TerminalWindowKey,
    listed_title: ListedTitle,
    shown_pid: ProcessId,
    pids: Vec<ProcessId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TerminalAgent {
    KittyRemoteControl,
    WeztermCli,
    PtyShells,
}

impl TerminalAgent {
    fn serving(app_id: &str, agents: &WindowAgentsConfig) -> Option<Self> {
        match app_id {
            KITTY_APP_ID if agents.kitty == TerminalAgentUse::Enabled => {
                Some(TerminalAgent::KittyRemoteControl)
            }
            WEZTERM_APP_ID if agents.wezterm == TerminalAgentUse::Enabled => {
                Some(TerminalAgent::WeztermCli)
            }
            _ if agents.pty_shells == TerminalAgentUse::Enabled
                && PTY_SHELL_APP_IDS.contains(&app_id) =>
            {
                Some(TerminalAgent::PtyShells)
            }
            _ => None,
        }
    }
}

pub fn open_kitty_window(kitty_pid: ProcessId, cwd: &Path) -> io::Result<()> {
    let socket = kitty::kitty_socket_path(kitty_pid)
        .ok_or_else(|| io::Error::other("kitty exposes no remote control socket"))?;
    kitty::launch_os_window(&socket, cwd)
}

pub fn focus_terminal_pane(
    app_id: &str,
    terminal_pid: ProcessId,
    shell_pid: ProcessId,
) -> io::Result<()> {
    match app_id {
        KITTY_APP_ID => {
            let socket = kitty::kitty_socket_path(terminal_pid)
                .ok_or_else(|| io::Error::other("kitty exposes no remote control socket"))?;
            kitty::focus_window_running(&socket, shell_pid)
        }
        WEZTERM_APP_ID => wezterm::activate_pane_running(terminal_pid, shell_pid),
        _ => Ok(()),
    }
}

trait TerminalAgentAccess {
    fn list_terminal_windows(
        &mut self,
        agent: TerminalAgent,
        process: ProcessId,
        compositor_window_count: usize,
    ) -> io::Result<Vec<TerminalWindow>>;
}

#[derive(Debug)]
struct LiveTerminalAgents;

impl TerminalAgentAccess for LiveTerminalAgents {
    fn list_terminal_windows(
        &mut self,
        agent: TerminalAgent,
        process: ProcessId,
        compositor_window_count: usize,
    ) -> io::Result<Vec<TerminalWindow>> {
        match agent {
            TerminalAgent::KittyRemoteControl => {
                let socket = kitty::kitty_socket_path(process)
                    .ok_or_else(|| io::Error::other("kitty exposes no remote control socket"))?;
                kitty::list(&socket, process)
            }
            TerminalAgent::WeztermCli => wezterm::terminal_windows(process),
            TerminalAgent::PtyShells => Ok(pty_shells::terminal_windows(
                process,
                compositor_window_count,
            )),
        }
    }
}

#[derive(Debug)]
pub struct PairingWorker {
    pairing: Pairing,
    access: LiveTerminalAgents,
}

#[derive(Debug)]
pub enum PairingRefresh {
    Refreshed {
        processes: WindowProcesses,
        worker: PairingWorker,
    },
    WorkerLost,
}

impl From<WindowAgentsConfig> for PairingWorker {
    fn from(agents: WindowAgentsConfig) -> Self {
        Self {
            pairing: Pairing::new(agents),
            access: LiveTerminalAgents,
        }
    }
}

impl PairingWorker {
    pub async fn refreshed(mut self, compositor: CompositorWindowState) -> PairingRefresh {
        spawn_blocking(move || {
            let processes = self.pairing.refresh(&compositor, &mut self.access);
            PairingRefresh::Refreshed {
                processes,
                worker: self,
            }
        })
        .await
        .unwrap_or_else(|join_failure| {
            tracing::warn!(error = %join_failure, "window pairing refresh task failed");
            PairingRefresh::WorkerLost
        })
    }
}
