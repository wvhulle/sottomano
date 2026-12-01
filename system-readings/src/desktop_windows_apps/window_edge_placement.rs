use std::{cmp::Ordering, collections::HashMap};

use sottomano_compositor_model::{
    compositor_window_facts::{
        OverviewVisibility, ScrollingPosition, WindowAppId, WindowFocus, WindowPid,
        WindowWorkspace, WorkspaceActiveWindow, WorkspaceActivity, WorkspaceOutput,
    },
    compositor_window_state::{CompositorWindow, CompositorWindowLayout, CompositorWindowState},
};
use sottomano_toml_config::screen_edges::{HEdge, VEdge};

#[derive(Debug, Clone)]
pub struct WindowEdge {
    pub vertical: VEdge,
    pub horizontal: HEdge,
    pub output: WorkspaceOutput,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusedWindow {
    Window(u64),
    NoFocusedWindow,
}

pub struct Placement {
    workspace_by_window: HashMap<u64, u64>,
    pub focused_window: FocusedWindow,
    pub focused_output: WorkspaceOutput,
    output_by_workspace: HashMap<u64, String>,
    edges: HashMap<u64, WindowEdge>,
    viewed_layouts: HashMap<u64, CompositorWindowLayout>,
    windows: Vec<WindowIdentity>,
}

struct WindowIdentity {
    id: u64,
    app_id: WindowAppId,
    pid: WindowPid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessWindows {
    Owns(u64),
    OwnsNone,
    OwnsSeveral,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowOwner {
    App(String),
    Process(u32),
}

impl Placement {
    #[must_use]
    pub fn derive(state: &CompositorWindowState) -> Self {
        let mut ws_idx = HashMap::new();
        let mut output_by_workspace = HashMap::new();
        let mut active_ws_by_output: HashMap<String, OutputActiveWorkspace> = HashMap::new();
        let mut ws_active_window = HashMap::new();
        let mut focused_workspace_output = WorkspaceOutput::Unassigned;
        for workspace in state.workspaces.values() {
            ws_idx.insert(workspace.id, workspace.index);
            if let WorkspaceOutput::Assigned(output) = &workspace.output {
                output_by_workspace.insert(workspace.id, output.clone());
                if workspace.activity != WorkspaceActivity::Inactive {
                    active_ws_by_output.insert(
                        output.clone(),
                        OutputActiveWorkspace {
                            id: workspace.id,
                            idx: workspace.index,
                        },
                    );
                }
                if workspace.activity == WorkspaceActivity::Focused {
                    focused_workspace_output = WorkspaceOutput::Assigned(output.clone());
                }
            }
            if let WorkspaceActiveWindow::Window(active) = workspace.active_window {
                ws_active_window.insert(workspace.id, active);
            }
        }

        let mut workspace_by_window = HashMap::new();
        let mut column_by_window = HashMap::new();
        let mut focused_window = FocusedWindow::NoFocusedWindow;
        let mut windows = Vec::new();
        let mut viewed_layouts = HashMap::new();
        for window in state.windows.values() {
            if let WindowWorkspace::OnWorkspace(ws) = window.workspace {
                workspace_by_window.insert(window.id, ws);
            }
            if state.overview == OverviewVisibility::Closed
                && workspace_viewing(window, &output_by_workspace, &active_ws_by_output)
                    == WorkspaceViewing::Viewed
            {
                viewed_layouts.insert(window.id, window.layout.clone());
            }
            if let ScrollingPosition::Tile { column, .. } = window.layout.scrolling_position {
                column_by_window.insert(window.id, column);
            }
            if window.focus == WindowFocus::Focused {
                focused_window = FocusedWindow::Window(window.id);
            }
            windows.push(WindowIdentity {
                id: window.id,
                app_id: window.app_id.clone(),
                pid: window.pid,
            });
        }

        let edges = workspace_by_window
            .iter()
            .map(|(&id, &ws)| {
                let output = output_by_workspace.get(&ws).cloned();
                let active_ws = output
                    .as_ref()
                    .and_then(|workspace_output| active_ws_by_output.get(workspace_output));
                let vertical =
                    vertical_edge(ws_idx.get(&ws).copied(), active_ws.map(|active| active.idx));
                let horizontal = if active_ws.is_some_and(|active| active.id == ws) {
                    let ws_focused_col = ws_active_window
                        .get(&ws)
                        .and_then(|win| column_by_window.get(win).copied());
                    horizontal_edge(column_by_window.get(&id).copied(), ws_focused_col)
                } else {
                    HEdge::Center
                };
                (
                    id,
                    WindowEdge {
                        vertical,
                        horizontal,
                        output: output
                            .map_or(WorkspaceOutput::Unassigned, WorkspaceOutput::Assigned),
                    },
                )
            })
            .collect();

        let focused_output = match focused_window {
            FocusedWindow::Window(window_id) => workspace_by_window
                .get(&window_id)
                .and_then(|workspace_id| output_by_workspace.get(workspace_id))
                .cloned()
                .map_or(focused_workspace_output, WorkspaceOutput::Assigned),
            FocusedWindow::NoFocusedWindow => focused_workspace_output,
        };

        Self {
            workspace_by_window,
            focused_window,
            focused_output,
            output_by_workspace,
            edges,
            viewed_layouts,
            windows,
        }
    }

    #[must_use]
    pub fn viewed_window_layout(&self, id: u64) -> Option<&CompositorWindowLayout> {
        self.viewed_layouts.get(&id)
    }

    #[must_use]
    pub fn window_edge(&self, id: u64) -> WindowEdge {
        self.edges.get(&id).cloned().unwrap_or(WindowEdge {
            vertical: VEdge::Center,
            horizontal: HEdge::Center,
            output: WorkspaceOutput::Unassigned,
        })
    }

    #[must_use]
    pub fn workspace_of_window(&self, id: u64) -> Option<u64> {
        self.workspace_by_window.get(&id).copied()
    }

    pub fn output_of_workspace(&self, ws: u64) -> Option<&str> {
        self.output_by_workspace.get(&ws).map(String::as_str)
    }

    #[must_use]
    pub fn active_workspace_for_move(&self) -> Option<u64> {
        let FocusedWindow::Window(window_id) = self.focused_window else {
            return None;
        };
        self.workspace_by_window.get(&window_id).copied()
    }

    #[must_use]
    pub fn window_owned_by(&self, owner: &WindowOwner) -> Option<u64> {
        let mut matching = self.windows.iter().filter(|window| match owner {
            WindowOwner::App(app_id) => {
                matches!(&window.app_id, WindowAppId::Reported(window_app_id) if window_app_id == app_id)
            }
            WindowOwner::Process(pid) => window_pid_matches(window.pid, *pid),
        });
        unique(&mut matching).map(|window| window.id)
    }

    #[must_use]
    pub fn process_owns_window(&self, pid: u32) -> bool {
        self.windows
            .iter()
            .any(|window| window_pid_matches(window.pid, pid))
    }

    #[must_use]
    pub fn process_windows(&self, pid: u32) -> ProcessWindows {
        let owned: Vec<u64> = self
            .windows
            .iter()
            .filter(|window| window_pid_matches(window.pid, pid))
            .map(|window| window.id)
            .collect();
        match owned.as_slice() {
            [] => ProcessWindows::OwnsNone,
            [window] => ProcessWindows::Owns(*window),
            _ => ProcessWindows::OwnsSeveral,
        }
    }

    #[must_use]
    pub fn window_of_process_ancestry(&self, ancestry: &[u32]) -> Option<u64> {
        ancestry
            .iter()
            .find_map(|&ancestor_pid| match self.process_windows(ancestor_pid) {
                ProcessWindows::Owns(window) => Some(Some(window)),
                ProcessWindows::OwnsSeveral => Some(None),
                ProcessWindows::OwnsNone => None,
            })
            .flatten()
    }

    #[must_use]
    pub fn window_on_focused_workspace(&self, id: u64) -> bool {
        self.active_workspace_for_move()
            .is_some_and(|focused_workspace| {
                self.workspace_of_window(id) == Some(focused_workspace)
            })
    }
}

fn window_pid_matches(window_pid: WindowPid, process_id: u32) -> bool {
    match window_pid {
        WindowPid::Reported(window_pid) => u32::try_from(window_pid) == Ok(process_id),
        WindowPid::Unreported => false,
    }
}

struct OutputActiveWorkspace {
    id: u64,
    idx: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WorkspaceViewing {
    Viewed,
    Hidden,
}

fn workspace_viewing(
    window: &CompositorWindow,
    output_by_workspace: &HashMap<u64, String>,
    active_ws_by_output: &HashMap<String, OutputActiveWorkspace>,
) -> WorkspaceViewing {
    let WindowWorkspace::OnWorkspace(workspace) = window.workspace else {
        return WorkspaceViewing::Hidden;
    };
    if output_by_workspace
        .get(&workspace)
        .and_then(|output| active_ws_by_output.get(output))
        .is_some_and(|active| active.id == workspace)
    {
        WorkspaceViewing::Viewed
    } else {
        WorkspaceViewing::Hidden
    }
}

fn vertical_edge(window_ws_idx: Option<u8>, active_ws_idx: Option<u8>) -> VEdge {
    let Some(window_workspace) = window_ws_idx else {
        return VEdge::Center;
    };
    let Some(active_workspace) = active_ws_idx else {
        return VEdge::Center;
    };
    match window_workspace.cmp(&active_workspace) {
        Ordering::Less => VEdge::Top,
        Ordering::Greater => VEdge::Bottom,
        Ordering::Equal => VEdge::Center,
    }
}

fn horizontal_edge(window_col: Option<usize>, ws_focused_col: Option<usize>) -> HEdge {
    let Some(window_column) = window_col else {
        return HEdge::Center;
    };
    let Some(focused_column) = ws_focused_col else {
        return HEdge::Center;
    };
    match window_column.cmp(&focused_column) {
        Ordering::Less => HEdge::Left,
        Ordering::Greater => HEdge::Right,
        Ordering::Equal => HEdge::Center,
    }
}

fn unique<T>(iter: &mut impl Iterator<Item = T>) -> Option<T> {
    let first = iter.next()?;
    match iter.next() {
        Some(_) => None,
        None => Some(first),
    }
}

#[cfg(test)]
mod tests {
    use sottomano_compositor_model::{
        compositor_test_windows::{unnamed_compositor_workspace, unplaced_compositor_window},
        compositor_window_facts::{WindowFocus, WindowPid, WindowWorkspace, WorkspaceActivity},
        compositor_window_state::{CompositorWindow, CompositorWindowState},
    };

    use super::Placement;

    const TERMINAL_PID: i32 = 300;

    fn window_of_process(id: u64, pid: i32, workspace: u64) -> CompositorWindow {
        CompositorWindow {
            pid: WindowPid::Reported(pid),
            workspace: WindowWorkspace::OnWorkspace(workspace),
            ..unplaced_compositor_window(id)
        }
    }

    fn placement_with(windows: Vec<CompositorWindow>) -> Placement {
        let mut other_workspace = unnamed_compositor_workspace(2);
        other_workspace.activity = WorkspaceActivity::Active;
        Placement::derive(&CompositorWindowState::indexed_by_id(
            [unnamed_compositor_workspace(1), other_workspace],
            windows,
        ))
    }

    #[test]
    fn the_nearest_window_owning_ancestor_is_the_sender_window() {
        let placement = placement_with(vec![window_of_process(10, TERMINAL_PID, 1)]);
        let notify_send_ancestry = [500, 400, 300, 200];
        assert_eq!(
            placement.window_of_process_ancestry(&notify_send_ancestry),
            Some(10)
        );
    }

    #[test]
    fn an_ancestor_owning_several_windows_is_not_guessed() {
        let placement = placement_with(vec![
            window_of_process(10, TERMINAL_PID, 1),
            window_of_process(11, TERMINAL_PID, 1),
            window_of_process(12, 200, 1),
        ]);
        assert_eq!(placement.window_of_process_ancestry(&[400, 300, 200]), None);
    }

    #[test]
    fn a_windowless_ancestry_has_no_sender_window() {
        let placement = placement_with(vec![window_of_process(10, TERMINAL_PID, 1)]);
        assert_eq!(placement.window_of_process_ancestry(&[400, 200]), None);
    }

    #[test]
    fn a_window_shares_the_focused_workspace_only_when_its_workspace_holds_focus() {
        let mut focused = window_of_process(10, TERMINAL_PID, 1);
        focused.focus = WindowFocus::Focused;
        let placement = placement_with(vec![
            focused,
            window_of_process(11, 200, 1),
            window_of_process(12, 201, 2),
        ]);
        assert!(placement.window_on_focused_workspace(11));
        assert!(!placement.window_on_focused_workspace(12));
    }
}
