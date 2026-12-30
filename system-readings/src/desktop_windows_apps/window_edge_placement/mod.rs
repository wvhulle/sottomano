use std::{cmp::Ordering, collections::HashMap};

use sottomano_bus_contract::{
    browser_page_reports::BrowserWindowId, browser_window_marker::MarkedTitle,
};
use sottomano_compositor_model::{
    compositor_ids::{WindowId, WorkspaceId},
    compositor_window_facts::{
        OverviewVisibility, ScrollingPosition, WindowAppId, WindowFocus, WindowPid, WindowTitle,
        WindowWorkspace, WorkspaceActiveWindow, WorkspaceActivity, WorkspaceOutput,
    },
    compositor_window_state::{CompositorWindow, CompositorWindowLayout, CompositorWindowState},
};
use sottomano_system_ids::ProcessId;
use sottomano_toml_config::screen_edges::{HEdge, VEdge};

#[derive(Debug, Clone)]
pub struct WindowEdge {
    pub vertical: VEdge,
    pub horizontal: HEdge,
    pub output: WorkspaceOutput,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusedWindow {
    Window(WindowId),
    NoFocusedWindow,
}

pub struct Placement {
    workspace_by_window: HashMap<WindowId, WorkspaceId>,
    pub focused_window: FocusedWindow,
    pub focused_output: WorkspaceOutput,
    output_by_workspace: HashMap<WorkspaceId, String>,
    edges: HashMap<WindowId, WindowEdge>,
    viewed_layouts: HashMap<WindowId, CompositorWindowLayout>,
    windows: Vec<WindowIdentity>,
}

struct WindowIdentity {
    id: WindowId,
    app_id: WindowAppId,
    title: WindowTitle,
    pid: WindowPid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowProgram {
    pub app_id: String,
    pub pid: ProcessId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessWindows {
    Owns(WindowId),
    OwnsNone,
    OwnsSeveral,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowOwner {
    App(String),
    Process(ProcessId),
    TitledApp { app_id: String, title_part: String },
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
                title: window.title.clone(),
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
                let vertical = ws_idx
                    .get(&ws)
                    .and_then(|window_workspace| {
                        active_ws.map(|active| vertical_edge(*window_workspace, active.idx))
                    })
                    .unwrap_or(VEdge::Center);
                let horizontal = if active_ws.is_some_and(|active| active.id == ws) {
                    let ws_focused_col = ws_active_window
                        .get(&ws)
                        .and_then(|win| column_by_window.get(win).copied());
                    column_by_window
                        .get(&id)
                        .and_then(|window_column| {
                            ws_focused_col.map(|focused_column| {
                                horizontal_edge(*window_column, focused_column)
                            })
                        })
                        .unwrap_or(HEdge::Center)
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
    pub fn viewed_window_layout(&self, id: WindowId) -> Option<&CompositorWindowLayout> {
        self.viewed_layouts.get(&id)
    }

    #[must_use]
    pub fn window_edge(&self, id: WindowId) -> WindowEdge {
        self.edges.get(&id).cloned().unwrap_or(WindowEdge {
            vertical: VEdge::Center,
            horizontal: HEdge::Center,
            output: WorkspaceOutput::Unassigned,
        })
    }

    #[must_use]
    pub fn workspace_of_window(&self, id: WindowId) -> Option<WorkspaceId> {
        self.workspace_by_window.get(&id).copied()
    }

    pub fn output_of_workspace(&self, ws: WorkspaceId) -> Option<&str> {
        self.output_by_workspace.get(&ws).map(String::as_str)
    }

    #[must_use]
    pub fn active_workspace_for_move(&self) -> Option<WorkspaceId> {
        let FocusedWindow::Window(window_id) = self.focused_window else {
            return None;
        };
        self.workspace_by_window.get(&window_id).copied()
    }

    #[must_use]
    pub fn window_owned_by(&self, owner: &WindowOwner) -> Option<WindowId> {
        let mut matching = self.windows.iter().filter(|window| match owner {
            WindowOwner::App(app_id) => {
                matches!(&window.app_id, WindowAppId::Reported(window_app_id) if window_app_id == app_id)
            }
            WindowOwner::Process(pid) => window_pid_matches(window.pid, *pid),
            WindowOwner::TitledApp {
                app_id,
                title_part,
            } => {
                matches!(&window.app_id, WindowAppId::Reported(window_app_id) if window_app_id == app_id)
                    && matches!(&window.title, WindowTitle::Titled(title) if title.contains(title_part.as_str()))
            }
        });
        unique(&mut matching).map(|window| window.id)
    }

    #[must_use]
    pub fn browser_window(
        &self,
        sender_ancestry: &[ProcessId],
        browser_window: BrowserWindowId,
    ) -> Option<WindowId> {
        let mut matching = self
            .windows
            .iter()
            .filter(|window| {
                sender_ancestry
                    .iter()
                    .any(|&ancestor_pid| window_pid_matches(window.pid, ancestor_pid))
            })
            .filter(|window| {
                matches!(
                    &window.title,
                    WindowTitle::Titled(raw_title)
                        if matches!(
                            MarkedTitle::from(raw_title.as_str()),
                            MarkedTitle::Marked { browser_window: marked_window, .. }
                                if marked_window == browser_window
                        )
                )
            });
        unique(&mut matching).map(|window| window.id)
    }

    #[must_use]
    pub fn window_program(&self, id: WindowId) -> Option<WindowProgram> {
        let window = self.windows.iter().find(|window| window.id == id)?;
        let WindowAppId::Reported(app_id) = &window.app_id else {
            return None;
        };
        let WindowPid::Reported(pid) = window.pid else {
            return None;
        };
        Some(WindowProgram {
            app_id: app_id.clone(),
            pid,
        })
    }

    #[must_use]
    pub fn process_owns_window(&self, pid: ProcessId) -> bool {
        self.windows
            .iter()
            .any(|window| window_pid_matches(window.pid, pid))
    }

    #[must_use]
    pub fn process_windows(&self, pid: ProcessId) -> ProcessWindows {
        let owned: Vec<WindowId> = self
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
    pub fn window_of_process_ancestry(&self, ancestry: &[ProcessId]) -> Option<WindowId> {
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
    pub fn window_on_focused_workspace(&self, id: WindowId) -> bool {
        self.active_workspace_for_move()
            .is_some_and(|focused_workspace| {
                self.workspace_of_window(id) == Some(focused_workspace)
            })
    }
}

fn window_pid_matches(window_pid: WindowPid, process_id: ProcessId) -> bool {
    match window_pid {
        WindowPid::Reported(window_pid) => window_pid == process_id,
        WindowPid::Unreported => false,
    }
}

struct OutputActiveWorkspace {
    id: WorkspaceId,
    idx: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WorkspaceViewing {
    Viewed,
    Hidden,
}

fn workspace_viewing(
    window: &CompositorWindow,
    output_by_workspace: &HashMap<WorkspaceId, String>,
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

fn vertical_edge(window_workspace: u8, active_workspace: u8) -> VEdge {
    match window_workspace.cmp(&active_workspace) {
        Ordering::Less => VEdge::Top,
        Ordering::Greater => VEdge::Bottom,
        Ordering::Equal => VEdge::Center,
    }
}

fn horizontal_edge(window_column: usize, focused_column: usize) -> HEdge {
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
mod browser_window_tests;
