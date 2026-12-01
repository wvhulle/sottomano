use corredo::transitions::MotionState;
use iced::{Element, Rectangle};
use sottomano_compositor_model::compositor_window_facts::WorkspaceOutput;
use sottomano_system_readings::{
    desktop_notifications::notification_data::{
        DesktopEntryHint, NotificationData, SenderWindowHint,
    },
    desktop_windows_apps::{
        terminal_emulator_windows::WindowProcesses,
        window_edge_placement::{FocusedWindow, Placement, WindowOwner},
    },
};
use sottomano_toml_config::{
    Config,
    screen_edges::{HEdge, VEdge},
};

use crate::notification_toasts::{
    NotificationSettings, toast_messages::NotificationMessage, toast_preferences::ToastArrangement,
    typing_under_cards::viewed_window_bounds,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ToastAnchor {
    Edge { vertical: VEdge, horizontal: HEdge },
    Window { id: u64, bounds: Rectangle },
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
    pub id: u32,
    pub anchor: ToastAnchor,
    pub card: Element<'view, NotificationMessage>,
    pub motion: MotionState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastWindow {
    Anchored(u64),
    Unanchored,
}

impl ToastWindow {
    pub fn resolve(
        data: &NotificationData,
        placement: &Placement,
        window_processes: &WindowProcesses,
    ) -> Self {
        let resolved = match data.window_id_hint {
            SenderWindowHint::Window(window) => Some(window),
            SenderWindowHint::TerminalShell(shell_pid) => {
                window_processes.window_hosting_shell(shell_pid)
            }
            SenderWindowHint::Unhinted => placement
                .window_of_process_ancestry(&data.sender_ancestry)
                .or_else(|| match &data.desktop_entry {
                    DesktopEntryHint::Entry(entry) => {
                        placement.window_owned_by(&WindowOwner::App(entry.clone()))
                    }
                    DesktopEntryHint::Unhinted => None,
                }),
        };
        tracing::debug!("toast {}: window {resolved:?}", data.id);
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
    pub fn open_in(self, placement: &Placement) -> Option<u64> {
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
) -> Option<u64> {
    match data.window_id_hint {
        SenderWindowHint::Window(window) => return Some(window),
        SenderWindowHint::TerminalShell(shell_pid) => {
            return window_processes.window_hosting_shell(shell_pid);
        }
        SenderWindowHint::Unhinted => {}
    }
    let (&sender_pid, ancestors) = data.sender_ancestry.split_first()?;
    if placement.process_owns_window(sender_pid) {
        return None;
    }
    placement.window_of_process_ancestry(ancestors)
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

#[cfg(test)]
mod tests {
    use sottomano_compositor_model::{
        compositor_test_windows::{unnamed_compositor_workspace, unplaced_compositor_window},
        compositor_window_facts::{WindowFocus, WindowPid, WindowWorkspace, WorkspaceActivity},
        compositor_window_state::{CompositorWindow, CompositorWindowState},
    };
    use sottomano_system_readings::{
        desktop_notifications::notification_data::{NotificationData, SenderWindowHint},
        desktop_windows_apps::{
            terminal_emulator_windows::WindowProcesses, window_edge_placement::Placement,
        },
    };

    use super::{AnchoredWindowFocus, ToastWindow, delegated_sender_window};

    const TERMINAL_WINDOW: u64 = 10;
    const TERMINAL_PID: i32 = 300;
    const BROWSER_WINDOW: u64 = 20;
    const BROWSER_PID: i32 = 900;

    fn desktop(focused_window: u64, terminal_workspace: u64) -> Placement {
        let mut away_workspace = unnamed_compositor_workspace(2);
        away_workspace.activity = WorkspaceActivity::Active;
        let window = |id, pid, workspace| CompositorWindow {
            pid: WindowPid::Reported(pid),
            workspace: WindowWorkspace::OnWorkspace(workspace),
            focus: if id == focused_window {
                WindowFocus::Focused
            } else {
                WindowFocus::Unfocused
            },
            ..unplaced_compositor_window(id)
        };
        Placement::derive(&CompositorWindowState::indexed_by_id(
            [unnamed_compositor_workspace(1), away_workspace],
            [
                window(TERMINAL_WINDOW, TERMINAL_PID, terminal_workspace),
                window(BROWSER_WINDOW, BROWSER_PID, 1),
            ],
        ))
    }

    fn sent_through(ancestry: Vec<u32>) -> NotificationData {
        NotificationData {
            sender_ancestry: ancestry,
            ..NotificationData::default()
        }
    }

    fn sent_from_terminal_shell(shell_pid: i32) -> NotificationData {
        NotificationData {
            window_id_hint: SenderWindowHint::TerminalShell(shell_pid),
            ..NotificationData::default()
        }
    }

    fn terminal_hosting_shells() -> WindowProcesses {
        WindowProcesses::default().with_terminal_shells(TERMINAL_WINDOW, vec![401, 402])
    }

    #[test]
    fn a_toast_resolves_to_the_terminal_hosting_its_notify_send() {
        let placement = desktop(BROWSER_WINDOW, 2);
        let resolved = ToastWindow::resolve(
            &sent_through(vec![500, 400, 300]),
            &placement,
            &WindowProcesses::default(),
        );
        assert_eq!(resolved, ToastWindow::Anchored(TERMINAL_WINDOW));
    }

    #[test]
    fn a_terminal_shell_hint_anchors_to_the_window_hosting_that_shell() {
        let placement = desktop(BROWSER_WINDOW, 2);
        let resolved = ToastWindow::resolve(
            &sent_from_terminal_shell(402),
            &placement,
            &terminal_hosting_shells(),
        );
        assert_eq!(resolved, ToastWindow::Anchored(TERMINAL_WINDOW));
    }

    #[test]
    fn an_unpaired_terminal_shell_hint_leaves_the_toast_unanchored() {
        let placement = desktop(BROWSER_WINDOW, 2);
        let resolved = ToastWindow::resolve(
            &sent_from_terminal_shell(999),
            &placement,
            &terminal_hosting_shells(),
        );
        assert_eq!(resolved, ToastWindow::Unanchored);
    }

    #[test]
    fn a_helper_sender_delegates_to_its_window_owning_ancestor() {
        let placement = desktop(BROWSER_WINDOW, 2);
        assert_eq!(
            delegated_sender_window(
                &sent_through(vec![500, 400, 300]),
                &placement,
                &WindowProcesses::default()
            ),
            Some(TERMINAL_WINDOW)
        );
    }

    #[test]
    fn an_app_notifying_from_its_own_window_does_not_delegate() {
        let placement = desktop(BROWSER_WINDOW, 2);
        assert_eq!(
            delegated_sender_window(
                &sent_through(vec![900]),
                &placement,
                &WindowProcesses::default()
            ),
            None
        );
    }

    #[test]
    fn moving_a_window_is_pointless_when_it_shares_the_focused_workspace() {
        let terminal = ToastWindow::Anchored(TERMINAL_WINDOW);
        assert_eq!(
            terminal.focus_within(&desktop(TERMINAL_WINDOW, 1)),
            AnchoredWindowFocus::Focused
        );
        assert!(
            terminal
                .focus_within(&desktop(BROWSER_WINDOW, 1))
                .makes_move_pointless()
        );
        assert!(
            !terminal
                .focus_within(&desktop(BROWSER_WINDOW, 2))
                .makes_move_pointless()
        );
    }

    #[test]
    fn an_unanchored_toast_has_unknown_window_focus() {
        assert_eq!(
            ToastWindow::Unanchored.focus_within(&desktop(BROWSER_WINDOW, 1)),
            AnchoredWindowFocus::Unknown
        );
    }
}
