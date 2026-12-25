use std::{collections::BTreeSet, error::Error, fmt};

use crate::{
    compositor_ids::{WindowId, WorkspaceId},
    program_launches::ProgramLaunch,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompositorRequest {
    FocusWindow(WindowId),
    CloseWindow(WindowId),
    CloseFocusedWindow,
    FocusWorkspace(WorkspaceId),
    MoveWorkspaceToIndex {
        workspace: WorkspaceId,
        index: usize,
    },
    MoveNamedWorkspaceToIndex {
        name: String,
        index: usize,
    },
    MoveWindowToWorkspace {
        window: WindowId,
        workspace: WorkspaceId,
        focus_follow: FocusFollow,
    },
    MoveFocusedColumnToIndex(usize),
    FocusLeft,
    FocusRight,
    FocusUp,
    FocusDown,
    MoveLeft,
    MoveRight,
    FocusWorkspaceUp,
    FocusWorkspaceDown,
    MoveFocusedWindowToWorkspaceUp,
    MoveFocusedWindowToWorkspaceDown,
    FocusPreviousWindow,
    ToggleOverview,
    MaximizeFocused,
    CenterFocused,
    Spawn(ProgramLaunch),
    PowerOffMonitors,
    Quit,
    ReloadConfig,
    RetagWindow {
        window: WindowId,
        untagged_names: BTreeSet<String>,
        tagged_names: BTreeSet<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusFollow {
    FollowWindow,
    StayOnCurrent,
}

#[derive(Debug, Clone)]
pub enum CompositorRequestFailure {
    Rejected {
        request: String,
        reason: String,
    },
    Unreachable {
        request: String,
        reason: String,
    },
    Unsupported {
        request: String,
        compositor: &'static str,
    },
    WorkspaceGone {
        request: String,
    },
    ProgramMissing {
        program: String,
    },
    DirectoryMissing {
        directory: String,
    },
}

impl CompositorRequestFailure {
    #[must_use]
    pub fn summary(&self) -> &'static str {
        match self {
            CompositorRequestFailure::Rejected { .. } => {
                "The compositor refused a request from the bar"
            }
            CompositorRequestFailure::Unreachable { .. } => {
                "The bar could not reach the compositor"
            }
            CompositorRequestFailure::Unsupported { .. } => {
                "The compositor has no equivalent for this request"
            }
            CompositorRequestFailure::WorkspaceGone { .. } => {
                "The workspace closed before the request reached the compositor"
            }
            CompositorRequestFailure::ProgramMissing { .. } => "Could not open a program",
            CompositorRequestFailure::DirectoryMissing { .. } => {
                "Could not open a program in its directory"
            }
        }
    }

    #[must_use]
    pub fn reason(&self) -> &str {
        match self {
            CompositorRequestFailure::Rejected { reason, .. }
            | CompositorRequestFailure::Unreachable { reason, .. } => reason,
            CompositorRequestFailure::Unsupported { compositor, .. } => compositor,
            CompositorRequestFailure::WorkspaceGone { .. } => "the compositor no longer lists it",
            CompositorRequestFailure::ProgramMissing { .. } => {
                "not installed, or not on the bar's PATH"
            }
            CompositorRequestFailure::DirectoryMissing { .. } => "the directory does not exist",
        }
    }

    #[must_use]
    pub fn request(&self) -> &str {
        match self {
            CompositorRequestFailure::Rejected { request, .. }
            | CompositorRequestFailure::Unreachable { request, .. }
            | CompositorRequestFailure::Unsupported { request, .. }
            | CompositorRequestFailure::WorkspaceGone { request } => request,
            CompositorRequestFailure::ProgramMissing { program } => program,
            CompositorRequestFailure::DirectoryMissing { directory } => directory,
        }
    }
}

impl fmt::Display for CompositorRequestFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}: {} ({})",
            self.summary(),
            self.reason(),
            self.request()
        )
    }
}

impl Error for CompositorRequestFailure {}
