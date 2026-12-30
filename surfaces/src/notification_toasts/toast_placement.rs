use iced::{Element, Rectangle};
use sottomano_compositor_model::{
    compositor_ids::WindowId, compositor_window_facts::WorkspaceOutput,
};
use sottomano_system_ids::ProcessId;
use sottomano_system_readings::{
    desktop_notifications::notification_data::{
        DesktopEntryHint, NotificationData, SenderWindowHint,
    },
    desktop_windows_apps::{
        terminal_pairing::{ShellHosting, WindowProcesses},
        window_edge_placement::{FocusedWindow, Placement, ProcessWindows, WindowOwner},
    },
};
use sottomano_toml_config::{
    Config,
    screen_edges::{HEdge, VEdge},
};

use crate::notification_toasts::{
    NotificationSettings, toast_identity::ToastId, toast_messages::NotificationMessage,
    toast_preferences::ToastArrangement, typing_under_cards::viewed_window_bounds,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ToastAnchor {
    Edge { vertical: VEdge, horizontal: HEdge },
    Window { id: WindowId, bounds: Rectangle },
}

pub struct ToastPlacement {
    pub window: ToastWindow,
    pub window_focus: AnchoredWindowFocus,
    pub output: WorkspaceOutput,
    pub anchor: ToastAnchor,
}

impl ToastPlacement {
    #[must_use]
    pub fn assigned_output(&self) -> Option<&str> {
        match &self.output {
            WorkspaceOutput::Assigned(output) => Some(output),
            WorkspaceOutput::Unassigned => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchoredWindowFocus {
    Focused,
    OnFocusedWorkspace,
    Elsewhere,
    Unknown,
}

impl AnchoredWindowFocus {
    #[must_use]
    pub fn makes_move_pointless(self) -> bool {
        matches!(self, Self::Focused | Self::OnFocusedWorkspace)
    }
}

pub struct AnchoredToast<'view> {
    pub id: ToastId,
    pub anchor: ToastAnchor,
    pub card: Element<'view, NotificationMessage>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastWindow {
    Anchored(WindowId),
    Unanchored,
}

impl ToastWindow {
    pub fn resolve(
        data: &NotificationData,
        placement: &Placement,
        window_processes: &WindowProcesses,
    ) -> Self {
        let resolved = match &data.window_id_hint {
            SenderWindowHint::Window(window) => Some(*window),
            SenderWindowHint::TerminalShell(shell_pid) => {
                hosting_window(window_processes.shell_hosting(*shell_pid))
            }
            SenderWindowHint::TitledWindow { app_id, title_part } => {
                placement.window_owned_by(&WindowOwner::TitledApp {
                    app_id: app_id.clone(),
                    title_part: title_part.clone(),
                })
            }
            SenderWindowHint::BrowserWindow(browser_window) => {
                placement.browser_window(&data.sender_ancestry, *browser_window)
            }
            SenderWindowHint::Unhinted => {
                window_of_sender_ancestry(&data.sender_ancestry, placement, window_processes)
                    .or_else(|| match &data.desktop_entry {
                        DesktopEntryHint::Entry(entry) => {
                            placement.window_owned_by(&WindowOwner::App(entry.clone()))
                        }
                        DesktopEntryHint::Unhinted => None,
                    })
            }
        };
        tracing::debug!(window = ?resolved, "toast window resolved");
        resolved.map_or(Self::Unanchored, Self::Anchored)
    }

    #[must_use]
    pub fn focus_within(self, placement: &Placement) -> AnchoredWindowFocus {
        match self.open_in(placement) {
            None => AnchoredWindowFocus::Unknown,
            Some(id) if placement.focused_window == FocusedWindow::Window(id) => {
                AnchoredWindowFocus::Focused
            }
            Some(id) if placement.window_on_focused_workspace(id) => {
                AnchoredWindowFocus::OnFocusedWorkspace
            }
            Some(_) => AnchoredWindowFocus::Elsewhere,
        }
    }

    #[must_use]
    pub fn open_in(self, placement: &Placement) -> Option<WindowId> {
        match self {
            Self::Anchored(id) => placement.workspace_of_window(id).map(|_| id),
            Self::Unanchored => None,
        }
    }
}

#[must_use]
pub fn delegated_sender_window(
    data: &NotificationData,
    placement: &Placement,
    window_processes: &WindowProcesses,
) -> Option<WindowId> {
    match &data.window_id_hint {
        SenderWindowHint::Window(window) => return Some(*window),
        SenderWindowHint::TerminalShell(shell_pid) => {
            return hosting_window(window_processes.shell_hosting(*shell_pid));
        }
        SenderWindowHint::TitledWindow { app_id, title_part } => {
            return placement.window_owned_by(&WindowOwner::TitledApp {
                app_id: app_id.clone(),
                title_part: title_part.clone(),
            });
        }
        SenderWindowHint::BrowserWindow(browser_window) => {
            return placement.browser_window(&data.sender_ancestry, *browser_window);
        }
        SenderWindowHint::Unhinted => {}
    }
    let (&sender_pid, ancestors) = data.sender_ancestry.split_first()?;
    if placement.process_owns_window(sender_pid) {
        return None;
    }
    window_of_sender_ancestry(ancestors, placement, window_processes)
}

enum AncestorAnchor {
    Anchors(WindowId),
    Blocks,
    PassesThrough,
}

fn hosting_window(shell_hosting: ShellHosting) -> Option<WindowId> {
    match shell_hosting {
        ShellHosting::HostedIn(window) => Some(window),
        ShellHosting::Unhosted | ShellHosting::AmbiguouslyHosted => None,
    }
}

fn ancestor_anchor(
    ancestor_pid: ProcessId,
    placement: &Placement,
    window_processes: &WindowProcesses,
) -> AncestorAnchor {
    match window_processes.shell_hosting(ancestor_pid) {
        ShellHosting::HostedIn(window) => AncestorAnchor::Anchors(window),
        ShellHosting::AmbiguouslyHosted => AncestorAnchor::Blocks,
        ShellHosting::Unhosted => match placement.process_windows(ancestor_pid) {
            ProcessWindows::Owns(window) => AncestorAnchor::Anchors(window),
            ProcessWindows::OwnsSeveral => AncestorAnchor::Blocks,
            ProcessWindows::OwnsNone => AncestorAnchor::PassesThrough,
        },
    }
}

fn window_of_sender_ancestry(
    ancestry: &[ProcessId],
    placement: &Placement,
    window_processes: &WindowProcesses,
) -> Option<WindowId> {
    for &ancestor_pid in ancestry {
        match ancestor_anchor(ancestor_pid, placement, window_processes) {
            AncestorAnchor::Anchors(window) => return Some(window),
            AncestorAnchor::Blocks => return None,
            AncestorAnchor::PassesThrough => {}
        }
    }
    None
}

#[must_use]
pub fn placement_for(
    window: ToastWindow,
    placement: &Placement,
    notifications: NotificationSettings,
    config: &Config,
) -> ToastPlacement {
    let id = match notifications.toast_arrangement {
        ToastArrangement::BesideSender => window.open_in(placement),
        ToastArrangement::ScreenCorner => None,
    };

    let window_focus = window.focus_within(placement);
    let Some(id) = id else {
        let fallback_corner = config.notification_toasts.placement.fallback_corner;
        return ToastPlacement {
            window,
            window_focus,
            output: placement.focused_output.clone(),
            anchor: ToastAnchor::Edge {
                vertical: fallback_corner.vertical_edge(),
                horizontal: fallback_corner.horizontal_edge(),
            },
        };
    };

    let edge = placement.window_edge(id);
    let output = match edge.output {
        WorkspaceOutput::Assigned(output) => WorkspaceOutput::Assigned(output),
        WorkspaceOutput::Unassigned => placement.focused_output.clone(),
    };
    let anchor = match viewed_window_bounds(placement, id) {
        Some(bounds) => ToastAnchor::Window { id, bounds },
        None => ToastAnchor::Edge {
            vertical: edge.vertical,
            horizontal: edge.horizontal,
        },
    };
    ToastPlacement {
        window,
        window_focus,
        output,
        anchor,
    }
}
