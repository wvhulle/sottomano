use std::path::PathBuf;

use procfs::{ProcResult, process::Process};
use sottomano_app_integration::terminal::{PtyShellApp, TerminalAgent};
use sottomano_compositor_model::{
    compositor_window_facts::{WindowAppId, WindowPid},
    compositor_window_state::{CompositorWindow, CompositorWindowState},
};
use sottomano_system_ids::ProcessId;
use sottomano_toml_config::output_windows::WindowAgentsConfig;

use super::WindowProcesses;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LastFocusedTerminal {
    Kitty(ProcessId),
    Wezterm {
        shell_pid: ProcessId,
    },
    PtyShell {
        app: PtyShellApp,
        terminal_pid: ProcessId,
        shell_pid: ProcessId,
    },
    NoTerminal,
}

impl LastFocusedTerminal {
    #[must_use]
    pub fn among(
        compositor: &CompositorWindowState,
        window_processes: &WindowProcesses,
        agents: &WindowAgentsConfig,
    ) -> Self {
        compositor
            .windows
            .values()
            .filter_map(|window| {
                let terminal = Self::shown_by(window, window_processes, agents)?;
                Some((window.focused_at_monotonic, terminal))
            })
            .max_by_key(|(focused_at, _)| *focused_at)
            .map_or(LastFocusedTerminal::NoTerminal, |(_, terminal)| terminal)
    }

    fn shown_by(
        window: &CompositorWindow,
        window_processes: &WindowProcesses,
        agents: &WindowAgentsConfig,
    ) -> Option<Self> {
        let WindowAppId::Reported(app_id) = &window.app_id else {
            return None;
        };
        let WindowPid::Reported(terminal_pid) = window.pid else {
            return None;
        };
        match TerminalAgent::serving(app_id, agents)? {
            TerminalAgent::KittyRemoteControl => Some(LastFocusedTerminal::Kitty(terminal_pid)),
            TerminalAgent::WeztermCli => Some(LastFocusedTerminal::Wezterm {
                shell_pid: window_processes.shown_in(window.id)?,
            }),
            TerminalAgent::PtyShells(app) => Some(LastFocusedTerminal::PtyShell {
                app,
                terminal_pid,
                shell_pid: window_processes.shown_in(window.id)?,
            }),
        }
    }
}

pub fn shell_working_directory(shell_pid: ProcessId) -> ProcResult<PathBuf> {
    Process::try_from(shell_pid)?.cwd()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use sottomano_app_integration::terminal::PtyShellApp;
    use sottomano_compositor_model::{
        compositor_ids::WindowId,
        compositor_test_windows::unplaced_compositor_window,
        compositor_window_facts::{FocusTimestamp, WindowAppId, WindowPid},
        compositor_window_state::{CompositorWindow, CompositorWindowState},
    };
    use sottomano_system_ids::ProcessId;
    use sottomano_toml_config::output_windows::WindowAgentsConfig;

    use super::LastFocusedTerminal;
    use crate::desktop_windows_apps::terminal_pairing::WindowProcesses;

    const EARLIER_WINDOW: WindowId = WindowId::known(1);
    const LATER_WINDOW: WindowId = WindowId::known(2);
    const EARLIER_TERMINAL: ProcessId = ProcessId::known(700);
    const LATER_TERMINAL: ProcessId = ProcessId::known(800);
    const PAIRED_SHELL: ProcessId = ProcessId::known(1003);

    fn focused_window(
        window: WindowId,
        app_id: &str,
        process: ProcessId,
        focused_second: u64,
    ) -> CompositorWindow {
        CompositorWindow {
            app_id: WindowAppId::Reported(app_id.to_owned()),
            pid: WindowPid::Reported(process),
            focused_at_monotonic: FocusTimestamp::FocusedAt(Duration::from_secs(focused_second)),
            ..unplaced_compositor_window(window)
        }
    }

    fn last_focused_among<const WINDOW_COUNT: usize>(
        windows: [CompositorWindow; WINDOW_COUNT],
    ) -> LastFocusedTerminal {
        LastFocusedTerminal::among(
            &CompositorWindowState::indexed_by_id([], windows),
            &WindowProcesses::default().with_terminal_shells(EARLIER_WINDOW, vec![PAIRED_SHELL]),
            &WindowAgentsConfig::default(),
        )
    }

    #[test]
    fn an_unpaired_kitty_focused_last_wins_over_an_older_paired_terminal() {
        assert_eq!(
            last_focused_among([
                focused_window(EARLIER_WINDOW, "foot", EARLIER_TERMINAL, 10),
                focused_window(LATER_WINDOW, "kitty", LATER_TERMINAL, 20),
            ]),
            LastFocusedTerminal::Kitty(LATER_TERMINAL)
        );
    }

    #[test]
    fn an_unpaired_foot_window_is_skipped() {
        assert_eq!(
            last_focused_among([
                focused_window(EARLIER_WINDOW, "foot", EARLIER_TERMINAL, 10),
                focused_window(LATER_WINDOW, "foot", LATER_TERMINAL, 20),
            ]),
            LastFocusedTerminal::PtyShell {
                app: PtyShellApp::Foot,
                terminal_pid: EARLIER_TERMINAL,
                shell_pid: PAIRED_SHELL,
            }
        );
    }

    #[test]
    fn other_windows_are_no_terminal() {
        assert_eq!(
            last_focused_among([focused_window(LATER_WINDOW, "firefox", LATER_TERMINAL, 20)]),
            LastFocusedTerminal::NoTerminal
        );
    }
}
