use std::{fmt, num::ParseIntError, str::FromStr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WindowId(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorkspaceId(u64);

impl WindowId {
    #[must_use]
    pub const fn reported(compositor_window: u64) -> Self {
        WindowId(compositor_window)
    }
}

impl WorkspaceId {
    #[must_use]
    pub const fn reported(compositor_workspace: u64) -> Self {
        WorkspaceId(compositor_workspace)
    }
}

impl From<u64> for WindowId {
    fn from(compositor_window: u64) -> Self {
        WindowId(compositor_window)
    }
}

impl From<WindowId> for u64 {
    fn from(window: WindowId) -> Self {
        window.0
    }
}

impl From<u64> for WorkspaceId {
    fn from(compositor_workspace: u64) -> Self {
        WorkspaceId(compositor_workspace)
    }
}

impl From<WorkspaceId> for u64 {
    fn from(workspace: WorkspaceId) -> Self {
        workspace.0
    }
}

impl FromStr for WindowId {
    type Err = ParseIntError;

    fn from_str(window_text: &str) -> Result<Self, ParseIntError> {
        window_text.parse().map(WindowId)
    }
}

impl fmt::Display for WindowId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

impl fmt::Display for WorkspaceId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}
