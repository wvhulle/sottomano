use std::{cmp::Ordering, collections::HashMap};

use sottomano_compositor_model::{
    compositor_ids::{WindowId, WorkspaceId},
    compositor_window_facts::{
        Urgency, WindowAppId, WindowFocus, WindowWorkspace, WorkspaceActivity, WorkspaceName,
        WorkspaceOutput,
    },
    compositor_window_state::CompositorWindowState,
};

#[cfg(test)]
mod snapshot_pairing_tests;
mod window_entry_layout;

use sottomano_app_integration::{
    browser::firefox::firefox_tabs::FirefoxTabs, shell_integration::shell_label::ShellReports,
};
use sottomano_toml_config::output_windows::WindowAgentsConfig;
use window_entry_layout::win_entry;
pub use window_entry_layout::{WinEntry, WinLayout, WorkspacePlacement};

use crate::desktop_windows_apps::terminal_pairing::{TerminalPairing, WindowProcesses};

#[derive(Debug, Clone)]
pub struct WorkspaceIndicator {
    pub id: WorkspaceId,
    pub idx: u8,
    pub name: WorkspaceName,
    pub activity: WorkspaceActivity,
    pub urgency: Urgency,
}

#[derive(Debug, Clone, Copy)]
pub struct OutputActiveWorkspace<'snapshot> {
    pub output: &'snapshot str,
    pub workspace_id: WorkspaceId,
}

pub struct ActiveWorkspace<'snapshot> {
    pub output: &'snapshot str,
    pub name: &'snapshot WorkspaceName,
}

#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    workspaces: HashMap<String, Vec<WorkspaceIndicator>>,
    windows: HashMap<WorkspaceId, Vec<WinEntry>>,
    active: HashMap<String, WorkspaceId>,
}

impl Snapshot {
    #[must_use]
    pub fn derive(
        state: &CompositorWindowState,
        processes: &WindowProcesses,
        shell_reports: &ShellReports,
        firefox_tabs: &FirefoxTabs,
        agents: &WindowAgentsConfig,
    ) -> Self {
        let mut workspaces: HashMap<String, Vec<WorkspaceIndicator>> = HashMap::new();
        let mut active = HashMap::new();
        for workspace in state.workspaces.values() {
            let WorkspaceOutput::Assigned(output) = &workspace.output else {
                continue;
            };
            if workspace.activity != WorkspaceActivity::Inactive {
                active.insert(output.clone(), workspace.id);
            }
            workspaces
                .entry(output.clone())
                .or_default()
                .push(WorkspaceIndicator {
                    id: workspace.id,
                    idx: workspace.index,
                    name: workspace.name.clone(),
                    activity: workspace.activity,
                    urgency: workspace.urgency,
                });
        }
        for indicators in workspaces.values_mut() {
            indicators.sort_by_key(|indicator| indicator.idx);
        }

        let mut windows: HashMap<WorkspaceId, Vec<WinEntry>> = HashMap::new();
        for compositor_window in state.windows.values() {
            let WindowWorkspace::OnWorkspace(workspace) = compositor_window.workspace else {
                continue;
            };
            if processes.terminal_pairing(compositor_window, agents) == TerminalPairing::Awaiting {
                continue;
            }
            windows.entry(workspace).or_default().push(win_entry(
                compositor_window,
                processes,
                shell_reports,
                firefox_tabs,
            ));
        }
        for entries in windows.values_mut() {
            entries.sort_by(compare_reading_order);
        }

        Self {
            workspaces,
            windows,
            active,
        }
    }

    pub fn workspaces_for_output(&self, output: &str) -> &[WorkspaceIndicator] {
        self.workspaces.get(output).map_or(&[], Vec::as_slice)
    }

    pub fn windows_on_workspace(&self, workspace: WorkspaceId) -> &[WinEntry] {
        self.windows.get(&workspace).map_or(&[], Vec::as_slice)
    }

    pub fn all_windows(&self) -> impl Iterator<Item = &WinEntry> {
        self.windows.values().flatten()
    }

    #[must_use]
    pub fn active_workspace_id(&self, output: &str) -> Option<WorkspaceId> {
        self.active.get(output).copied()
    }

    pub fn active_workspace_ids_by_output(
        &self,
    ) -> impl Iterator<Item = OutputActiveWorkspace<'_>> {
        self.active
            .iter()
            .map(|(output, workspace_id)| OutputActiveWorkspace {
                output: output.as_str(),
                workspace_id: *workspace_id,
            })
    }

    pub fn active_workspaces(&self) -> impl Iterator<Item = ActiveWorkspace<'_>> {
        self.workspaces.iter().filter_map(|(output, indicators)| {
            let indicator = indicators
                .iter()
                .find(|indicator| indicator.activity != WorkspaceActivity::Inactive)?;
            Some(ActiveWorkspace {
                output,
                name: &indicator.name,
            })
        })
    }

    #[must_use]
    pub fn open_app_ids(&self, output: &str) -> Vec<String> {
        let Some(id) = self.active_workspace_id(output) else {
            return Vec::new();
        };
        let mut ids: Vec<String> = self
            .windows_on_workspace(id)
            .iter()
            .filter_map(|window_entry| match &window_entry.app_id {
                WindowAppId::Reported(app_id) => Some(app_id.clone()),
                WindowAppId::Unreported => None,
            })
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    #[must_use]
    pub fn with_workspace_moved(mut self, workspace: WorkspaceId, to_idx: usize) -> Self {
        let Some(indicators) = self
            .workspaces
            .values_mut()
            .find(|indicators| indicators.iter().any(|indicator| indicator.id == workspace))
        else {
            return self;
        };
        let Some(from) = indicators
            .iter()
            .position(|indicator| indicator.id == workspace)
        else {
            return self;
        };
        let moved = indicators.remove(from);
        let to_position = to_idx
            .checked_sub(1)
            .expect("compositor workspace indices start at 1");
        indicators.insert(to_position.min(indicators.len()), moved);
        indicators
            .iter_mut()
            .zip(1..)
            .for_each(|(indicator, idx)| indicator.idx = idx);
        self
    }

    #[must_use]
    pub fn with_column_moved(mut self, window: WindowId, to_column: usize) -> Self {
        let Some(from_column) = self
            .windows
            .values()
            .flatten()
            .find(|entry| entry.id == window)
            .and_then(|entry| entry.layout.column())
        else {
            return self;
        };
        self.windows.values_mut().for_each(|entries| {
            let holds_window = entries.iter().any(|entry| entry.id == window);
            entries.iter_mut().for_each(|entry| {
                entry.focus = if entry.id == window {
                    WindowFocus::Focused
                } else {
                    WindowFocus::Unfocused
                };
                if holds_window
                    && let WorkspacePlacement::ScrollingTile { column, .. } =
                        &mut entry.layout.placement
                {
                    *column = column_after_move(*column, from_column, to_column);
                }
            });
            if holds_window {
                entries.sort_by(compare_reading_order);
            }
        });
        self
    }

    #[must_use]
    pub fn with_window_moved_to_workspace(
        mut self,
        window: WindowId,
        workspace: WorkspaceId,
    ) -> Self {
        let Some(moved) = self.windows.values_mut().find_map(|entries| {
            let index = entries.iter().position(|entry| entry.id == window)?;
            Some(entries.remove(index))
        }) else {
            return self;
        };
        let target = self.windows.entry(workspace).or_default();
        let next_column = target
            .iter()
            .filter_map(|entry| entry.layout.column())
            .max()
            .map_or(1, |column| column + 1);
        let placement = match moved.layout.placement {
            WorkspacePlacement::ScrollingTile { .. } => WorkspacePlacement::ScrollingTile {
                column: next_column,
                tile: 1,
            },
            WorkspacePlacement::ScreenPosition { .. } | WorkspacePlacement::Unplaced => {
                WorkspacePlacement::Unplaced
            }
        };
        target.push(WinEntry {
            focus: WindowFocus::Unfocused,
            layout: WinLayout {
                placement,
                ..moved.layout.clone()
            },
            ..moved
        });
        target.sort_by(compare_reading_order);
        self
    }
}

fn compare_reading_order(left: &WinEntry, right: &WinEntry) -> Ordering {
    left.layout
        .tiling
        .cmp(&right.layout.tiling)
        .then_with(|| {
            left.layout
                .placement
                .compare_reading_order(&right.layout.placement)
        })
        .then_with(|| left.id.cmp(&right.id))
}

fn column_after_move(column: usize, from: usize, to: usize) -> usize {
    if column == from {
        to
    } else if from < column && column <= to {
        column - 1
    } else if to <= column && column < from {
        column + 1
    } else {
        column
    }
}
