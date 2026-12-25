pub mod last_focused_terminal;
#[cfg(test)]
mod pairing_tests;
pub mod pairing_worker_runs;
mod window_pairing;

use std::{
    collections::{HashMap, HashSet},
    io,
};

use sottomano_app_integration::terminal::{TerminalAgent, TerminalWindow};
use sottomano_compositor_model::{
    compositor_ids::WindowId,
    compositor_window_facts::WindowAppId,
    compositor_window_state::{CompositorWindow, CompositorWindowState},
};
use sottomano_system_ids::ProcessId;
use sottomano_toml_config::output_windows::WindowAgentsConfig;
use tokio::task::spawn_blocking;
use window_pairing::Pairing;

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
        agent.windows_of_process(process, compositor_window_count)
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
