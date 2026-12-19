use std::time::Duration;

pub use sottomano_ctl::system_ids::ProcessId;

use crate::compositor_ids::{WindowId, WorkspaceId};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum WindowTitle {
    Untitled,
    Titled(String),
}

impl From<String> for WindowTitle {
    fn from(reported_title: String) -> Self {
        if reported_title.is_empty() {
            WindowTitle::Untitled
        } else {
            WindowTitle::Titled(reported_title)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum WindowAppId {
    Unreported,
    Reported(String),
}

impl From<String> for WindowAppId {
    fn from(reported_app_id: String) -> Self {
        if reported_app_id.is_empty() {
            WindowAppId::Unreported
        } else {
            WindowAppId::Reported(reported_app_id)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowPid {
    Unreported,
    Reported(ProcessId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowWorkspace {
    Unplaced,
    OnWorkspace(WorkspaceId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowFocus {
    Focused,
    Unfocused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WindowTiling {
    Tiled,
    Floating,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Urgency {
    Urgent,
    NotUrgent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FocusTimestamp {
    NeverFocused,
    FocusedAt(Duration),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ScrollingPosition {
    #[default]
    OutsideScrolling,
    Tile {
        column: usize,
        tile: usize,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum TileViewPosition {
    #[default]
    OutsideView,
    InView {
        horizontal: f64,
        vertical: f64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum WorkspaceName {
    Unnamed,
    Named(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum WorkspaceOutput {
    Unassigned,
    Assigned(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkspaceActivity {
    Inactive,
    Active,
    Focused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkspaceActiveWindow {
    NoWindow,
    Window(WindowId),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OverviewVisibility {
    #[default]
    Closed,
    Open,
}
