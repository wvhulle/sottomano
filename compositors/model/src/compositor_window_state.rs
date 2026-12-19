use std::{
    collections::{BTreeSet, HashMap},
    time::Duration,
};

use crate::{
    compositor_ids::{WindowId, WorkspaceId},
    compositor_window_facts::{
        FocusTimestamp, OverviewVisibility, ScrollingPosition, TileViewPosition, Urgency,
        WindowAppId, WindowFocus, WindowPid, WindowTiling, WindowTitle, WindowWorkspace,
        WorkspaceActiveWindow, WorkspaceActivity, WorkspaceName, WorkspaceOutput,
    },
};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CompositorWindowLayout {
    pub scrolling_position: ScrollingPosition,
    pub tile_size: (f64, f64),
    pub window_size: (i32, i32),
    pub tile_position_in_view: TileViewPosition,
    pub window_offset_in_tile: (f64, f64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompositorWindow {
    pub id: WindowId,
    pub title: WindowTitle,
    pub app_id: WindowAppId,
    pub pid: WindowPid,
    pub workspace: WindowWorkspace,
    pub focus: WindowFocus,
    pub tiling: WindowTiling,
    pub urgency: Urgency,
    pub tags: BTreeSet<String>,
    pub layout: CompositorWindowLayout,
    pub focused_at_monotonic: FocusTimestamp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompositorWorkspace {
    pub id: WorkspaceId,
    pub index: u8,
    pub name: WorkspaceName,
    pub output: WorkspaceOutput,
    pub urgency: Urgency,
    pub activity: WorkspaceActivity,
    pub active_window: WorkspaceActiveWindow,
}

#[derive(Debug, Clone, Default)]
pub struct CompositorWindowState {
    pub workspaces: HashMap<WorkspaceId, CompositorWorkspace>,
    pub windows: HashMap<WindowId, CompositorWindow>,
    pub overview: OverviewVisibility,
}

impl CompositorWindowState {
    #[must_use]
    pub fn indexed_by_id(
        workspaces: impl IntoIterator<Item = CompositorWorkspace>,
        windows: impl IntoIterator<Item = CompositorWindow>,
    ) -> Self {
        Self {
            workspaces: workspaces
                .into_iter()
                .map(|workspace| (workspace.id, workspace))
                .collect(),
            windows: windows
                .into_iter()
                .map(|window| (window.id, window))
                .collect(),
            overview: OverviewVisibility::Closed,
        }
    }

    #[must_use]
    pub fn with_focus_times_from(
        mut self,
        previous: &CompositorWindowState,
        now: Duration,
    ) -> Self {
        for window in self.windows.values_mut() {
            let earlier = previous.windows.get(&window.id);
            let earlier_focus = earlier.map_or(WindowFocus::Unfocused, |earlier| earlier.focus);
            window.focused_at_monotonic = match (window.focus, earlier_focus) {
                (WindowFocus::Focused, WindowFocus::Unfocused) => FocusTimestamp::FocusedAt(now),
                _ => earlier.map_or(FocusTimestamp::NeverFocused, |earlier| {
                    earlier.focused_at_monotonic
                }),
            };
        }
        self
    }

    #[must_use]
    pub fn focused_workspace(&self) -> Option<&CompositorWorkspace> {
        self.workspaces
            .values()
            .find(|workspace| workspace.activity == WorkspaceActivity::Focused)
    }

    #[must_use]
    pub fn focused_window(&self) -> Option<&CompositorWindow> {
        self.windows
            .values()
            .find(|window| window.focus == WindowFocus::Focused)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CompositorChange {
    Windows,
    Workspaces,
    Focus,
    ConfigReload,
}

impl CompositorChange {
    pub const ALL: [CompositorChange; 4] = [
        CompositorChange::Windows,
        CompositorChange::Workspaces,
        CompositorChange::Focus,
        CompositorChange::ConfigReload,
    ];
}

#[derive(Debug, Clone)]
pub struct CompositorUpdate {
    pub state: CompositorWindowState,
    pub changes: BTreeSet<CompositorChange>,
}
