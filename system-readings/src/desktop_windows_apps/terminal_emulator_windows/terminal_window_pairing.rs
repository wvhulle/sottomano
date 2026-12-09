use std::{collections::HashMap, path::PathBuf};

use sottomano_compositor_model::{
    compositor_window_facts::{WindowAppId, WindowPid, WindowTitle},
    compositor_window_state::CompositorWindowState,
};
use sottomano_toml_config::output_windows::WindowAgentsConfig;

use super::{
    ListedTitle, PairedWindow, TerminalAgent, TerminalAgentAccess, TerminalWindow,
    TerminalWindowKey, WindowProcesses,
};

struct TerminalProcess {
    agent: TerminalAgent,
    compositor_windows: Vec<u64>,
}

struct WindowMatch {
    compositor_window: u64,
    terminal_window: TerminalWindowKey,
}

pub(super) struct Pairing {
    paired: HashMap<u64, TerminalWindowKey>,
    home: PathBuf,
    agents: WindowAgentsConfig,
}

impl Pairing {
    pub(super) fn new(home: PathBuf, agents: WindowAgentsConfig) -> Self {
        Self {
            paired: HashMap::new(),
            home,
            agents,
        }
    }

    pub(super) fn refresh(
        &mut self,
        compositor: &CompositorWindowState,
        access: &mut impl TerminalAgentAccess,
    ) -> WindowProcesses {
        self.paired
            .retain(|compositor_window, _| compositor.windows.contains_key(compositor_window));
        self.terminal_processes(compositor).into_iter().fold(
            WindowProcesses::default(),
            |mut processes, (process, terminal)| {
                let paired_windows = self.pair_process(process, &terminal, compositor, access);
                processes.unpairable_windows.extend(
                    terminal
                        .compositor_windows
                        .iter()
                        .filter(|compositor_window| {
                            !paired_windows.contains_key(compositor_window)
                        }),
                );
                processes.by_window.extend(paired_windows);
                processes
            },
        )
    }

    fn pair_process(
        &mut self,
        process: i32,
        terminal: &TerminalProcess,
        compositor: &CompositorWindowState,
        access: &mut impl TerminalAgentAccess,
    ) -> HashMap<u64, PairedWindow> {
        let terminal_windows = match access.list_terminal_windows(
            terminal.agent,
            process,
            terminal.compositor_windows.len(),
        ) {
            Ok(terminal_windows) => terminal_windows,
            Err(listing_error) => {
                tracing::debug!(process, error = %listing_error, "terminal unreachable");
                return HashMap::new();
            }
        };
        self.paired.retain(|_, key| {
            key.process != process
                || terminal_windows
                    .iter()
                    .any(|terminal_window| terminal_window.key == *key)
        });
        while let Some(window_match) =
            self.unambiguous_match(terminal, &terminal_windows, compositor)
        {
            self.paired
                .insert(window_match.compositor_window, window_match.terminal_window);
        }
        terminal_windows
            .iter()
            .flat_map(|terminal_window| {
                self.compositor_windows_paired_with(terminal_window.key)
                    .into_iter()
                    .map(|compositor_window| {
                        let compositor_title =
                            window_title(compositor, compositor_window).unwrap_or_default();
                        let paired_window = PairedWindow {
                            shown: terminal_window.shown_pid,
                            pids: terminal_window.pids.clone(),
                            terminal_label: terminal_window
                                .label_source
                                .terminal_label(compositor_title, &self.home),
                        };
                        (compositor_window, paired_window)
                    })
            })
            .collect()
    }

    fn unambiguous_match(
        &self,
        terminal: &TerminalProcess,
        terminal_windows: &[TerminalWindow],
        compositor: &CompositorWindowState,
    ) -> Option<WindowMatch> {
        let unpaired_compositor_windows: Vec<u64> = terminal
            .compositor_windows
            .iter()
            .copied()
            .filter(|compositor_window| !self.paired.contains_key(compositor_window))
            .collect();
        let unpaired_terminal_windows: Vec<&TerminalWindow> = terminal_windows
            .iter()
            .filter(|terminal_window| !self.paired.values().any(|key| *key == terminal_window.key))
            .collect();
        if let ([compositor_window], [terminal_window]) = (
            unpaired_compositor_windows.as_slice(),
            unpaired_terminal_windows.as_slice(),
        ) {
            return Some(WindowMatch {
                compositor_window: *compositor_window,
                terminal_window: terminal_window.key,
            });
        }
        unpaired_compositor_windows
            .iter()
            .find_map(|&compositor_window| {
                let title = window_title(compositor, compositor_window)?;
                let same_titled_window_count = unpaired_compositor_windows
                    .iter()
                    .filter(|&&other_window| window_title(compositor, other_window) == Some(title))
                    .count();
                if same_titled_window_count != 1 {
                    return None;
                }
                let same_titled_terminal_windows: Vec<&&TerminalWindow> = unpaired_terminal_windows
                    .iter()
                    .filter(|terminal_window| {
                        matches!(&terminal_window.listed_title, ListedTitle::Known(listed) if listed == title)
                    })
                    .collect();
                let [terminal_window] = same_titled_terminal_windows.as_slice() else {
                    return None;
                };
                Some(WindowMatch {
                    compositor_window,
                    terminal_window: terminal_window.key,
                })
            })
    }

    fn terminal_processes(
        &self,
        compositor: &CompositorWindowState,
    ) -> HashMap<i32, TerminalProcess> {
        compositor
            .windows
            .values()
            .filter_map(|window| {
                let WindowAppId::Reported(app_id) = &window.app_id else {
                    return None;
                };
                let WindowPid::Reported(pid) = window.pid else {
                    return None;
                };
                let agent = TerminalAgent::serving(app_id, &self.agents)?;
                Some((pid, agent, window.id))
            })
            .fold(
                HashMap::new(),
                |mut by_process, (process, agent, compositor_window)| {
                    by_process
                        .entry(process)
                        .or_insert_with(|| TerminalProcess {
                            agent,
                            compositor_windows: Vec::new(),
                        })
                        .compositor_windows
                        .push(compositor_window);
                    by_process
                },
            )
    }

    fn compositor_windows_paired_with(&self, key: TerminalWindowKey) -> Vec<u64> {
        self.paired
            .iter()
            .filter(|(_, paired)| **paired == key)
            .map(|(&compositor_window, _)| compositor_window)
            .collect()
    }
}

fn window_title(compositor: &CompositorWindowState, compositor_window: u64) -> Option<&str> {
    match &compositor.windows.get(&compositor_window)?.title {
        WindowTitle::Titled(title) => Some(title),
        WindowTitle::Untitled => None,
    }
}
