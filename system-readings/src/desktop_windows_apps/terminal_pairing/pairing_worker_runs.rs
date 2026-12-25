use std::mem;

use sottomano_compositor_model::compositor_window_state::CompositorWindowState;
use sottomano_toml_config::output_windows::{TerminalAgentUse, WindowAgentsConfig};

use super::{PairingRefresh, PairingWorker, WindowProcesses};

#[derive(Debug)]
pub enum WindowPairing {
    Disabled,
    Ready(PairingWorker),
    Refreshing { queued: QueuedWindowState },
}

#[derive(Debug)]
pub enum QueuedWindowState {
    Nothing,
    Latest(CompositorWindowState),
}

pub enum PairingRun<Refreshing> {
    Idle,
    Started(Refreshing),
}

pub enum PairedProcesses {
    Unchanged,
    Refreshed(WindowProcesses),
}

pub struct FinishedPairing<Refreshing> {
    pub paired_processes: PairedProcesses,
    pub next_run: PairingRun<Refreshing>,
}

impl From<&WindowAgentsConfig> for WindowPairing {
    fn from(agents: &WindowAgentsConfig) -> Self {
        if [agents.kitty, agents.wezterm, agents.pty_shells].contains(&TerminalAgentUse::Enabled) {
            WindowPairing::Ready(PairingWorker::from(agents.clone()))
        } else {
            WindowPairing::Disabled
        }
    }
}

impl WindowPairing {
    pub fn refresh(
        &mut self,
        compositor: &CompositorWindowState,
    ) -> PairingRun<impl Future<Output = PairingRefresh> + Send + use<>> {
        match mem::replace(self, WindowPairing::Disabled) {
            WindowPairing::Disabled => PairingRun::Idle,
            WindowPairing::Ready(worker) => {
                *self = WindowPairing::Refreshing {
                    queued: QueuedWindowState::Nothing,
                };
                PairingRun::Started(worker.refreshed(compositor.clone()))
            }
            WindowPairing::Refreshing { .. } => {
                *self = WindowPairing::Refreshing {
                    queued: QueuedWindowState::Latest(compositor.clone()),
                };
                PairingRun::Idle
            }
        }
    }

    pub fn finish(
        &mut self,
        refresh: PairingRefresh,
        agents: &WindowAgentsConfig,
    ) -> FinishedPairing<impl Future<Output = PairingRefresh> + Send + use<>> {
        let unchanged = FinishedPairing {
            paired_processes: PairedProcesses::Unchanged,
            next_run: PairingRun::Idle,
        };
        let queued = match mem::replace(self, WindowPairing::Disabled) {
            WindowPairing::Refreshing { queued } => queued,
            restarted @ (WindowPairing::Disabled | WindowPairing::Ready(_)) => {
                *self = restarted;
                return unchanged;
            }
        };
        let PairingRefresh::Refreshed { processes, worker } = refresh else {
            *self = WindowPairing::from(agents);
            return unchanged;
        };
        let next_run = match queued {
            QueuedWindowState::Nothing => {
                *self = WindowPairing::Ready(worker);
                PairingRun::Idle
            }
            QueuedWindowState::Latest(compositor) => {
                *self = WindowPairing::Refreshing {
                    queued: QueuedWindowState::Nothing,
                };
                PairingRun::Started(worker.refreshed(compositor))
            }
        };
        FinishedPairing {
            paired_processes: PairedProcesses::Refreshed(processes),
            next_run,
        }
    }
}
