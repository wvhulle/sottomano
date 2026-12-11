use niri_ipc::{Action, Request, WorkspaceReferenceArg, socket::Socket};
use sottomano_compositor_model::{
    compositor_backend::CompositorFeatureSupport,
    compositor_requests::{CompositorRequest, CompositorRequestFailure, FocusFollow},
};

fn niri_action(request: &CompositorRequest) -> Action {
    match request {
        CompositorRequest::FocusWindow(window) => Action::FocusWindow { id: *window },
        CompositorRequest::CloseWindow(window) => Action::CloseWindow { id: Some(*window) },
        CompositorRequest::CloseFocusedWindow => Action::CloseWindow { id: None },
        CompositorRequest::FocusWorkspace(workspace) => Action::FocusWorkspace {
            reference: WorkspaceReferenceArg::Id(*workspace),
        },
        CompositorRequest::MoveWorkspaceToIndex { workspace, index } => {
            Action::MoveWorkspaceToIndex {
                index: *index,
                reference: Some(WorkspaceReferenceArg::Id(*workspace)),
            }
        }
        CompositorRequest::MoveNamedWorkspaceToIndex { name, index } => {
            Action::MoveWorkspaceToIndex {
                index: *index,
                reference: Some(WorkspaceReferenceArg::Name(name.clone())),
            }
        }
        CompositorRequest::MoveWindowToWorkspace {
            window,
            workspace,
            focus_follow,
        } => Action::MoveWindowToWorkspace {
            window_id: Some(*window),
            reference: WorkspaceReferenceArg::Id(*workspace),
            focus: *focus_follow == FocusFollow::FollowWindow,
        },
        CompositorRequest::MoveFocusedColumnToIndex(index) => Action::MoveColumnToIndex {
            index: *index,
            focus: true,
        },
        CompositorRequest::FocusLeft => Action::FocusColumnLeft {},
        CompositorRequest::FocusRight => Action::FocusColumnRight {},
        CompositorRequest::FocusUp => Action::FocusWindowUp {},
        CompositorRequest::FocusDown => Action::FocusWindowDown {},
        CompositorRequest::MoveLeft => Action::MoveColumnLeft { focus: true },
        CompositorRequest::MoveRight => Action::MoveColumnRight { focus: true },
        CompositorRequest::FocusWorkspaceUp => Action::FocusWorkspaceUp {},
        CompositorRequest::FocusWorkspaceDown => Action::FocusWorkspaceDown {},
        CompositorRequest::MoveFocusedWindowToWorkspaceUp => {
            Action::MoveWindowToWorkspaceUp { focus: true }
        }
        CompositorRequest::MoveFocusedWindowToWorkspaceDown => {
            Action::MoveWindowToWorkspaceDown { focus: true }
        }
        CompositorRequest::FocusPreviousWindow => Action::FocusWindowPrevious {
            scope: None,
            filter: None,
        },
        CompositorRequest::ToggleOverview => Action::ToggleOverview {},
        CompositorRequest::MaximizeFocused => Action::MaximizeColumn {},
        CompositorRequest::CenterFocused => Action::CenterColumn {},
        CompositorRequest::Spawn(command) => Action::Spawn {
            command: command.clone(),
        },
        CompositorRequest::PowerOffMonitors => Action::PowerOffMonitors {},
        CompositorRequest::Quit => Action::Quit {
            skip_confirmation: true,
        },
        CompositorRequest::ReloadConfig => Action::LoadConfigFile { path: None },
        CompositorRequest::SetWindowTags { window, tags } => Action::SetWindowTags {
            id: *window,
            tags: tags.iter().cloned().collect(),
        },
    }
}

pub fn send_niri_request(request: &CompositorRequest) -> Result<(), CompositorRequestFailure> {
    let action = niri_action(request);
    let sent = Socket::connect().and_then(|mut socket| socket.send(Request::Action(action)));
    match sent {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(rejection)) => Err(CompositorRequestFailure::Rejected {
            request: format!("{request:?}"),
            reason: rejection,
        }),
        Err(connection_error) => Err(CompositorRequestFailure::Unreachable {
            request: format!("{request:?}"),
            reason: connection_error.to_string(),
        }),
    }
}

pub fn niri_window_tagging_support() -> CompositorFeatureSupport {
    let untagging_absent_window = Action::SetWindowTags {
        id: u64::MAX,
        tags: Vec::new(),
    };
    match Socket::connect()
        .and_then(|mut socket| socket.send(Request::Action(untagging_absent_window)))
    {
        Ok(Ok(_)) => CompositorFeatureSupport::Available,
        Ok(Err(rejection)) => {
            tracing::info!(
                reason = %rejection,
                "niri has no window tags; switch-heat borders need the wvhulle/niri fork"
            );
            CompositorFeatureSupport::Missing
        }
        Err(connection_error) => {
            tracing::warn!(error = %connection_error, "niri window tagging probe failed");
            CompositorFeatureSupport::Missing
        }
    }
}
