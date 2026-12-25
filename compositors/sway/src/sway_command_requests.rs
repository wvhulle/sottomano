use sottomano_compositor_model::{
    compositor_ids::WorkspaceId,
    compositor_requests::{CompositorRequest, FocusFollow},
    program_launches::ProgramLaunch,
};
use swayipc_types::{CommandType, Fallible, Workspace};

use crate::{sway_ipc_connection::SwayIpcConnection, sway_ipc_events::SwayNodeId};

pub(crate) enum SwayCommand {
    Text(String),
    Launch(ProgramLaunch),
    Unsupported,
}

fn quoted_workspace(name: &str) -> String {
    format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\""))
}

impl SwayCommand {
    pub(crate) fn new(
        request: &CompositorRequest,
        mut workspace_name: impl FnMut(WorkspaceId) -> Option<String>,
    ) -> Self {
        let text = |command: String| SwayCommand::Text(command);
        match request {
            CompositorRequest::FocusWindow(window) => text(format!("[con_id={window}] focus")),
            CompositorRequest::CloseWindow(window) => text(format!("[con_id={window}] kill")),
            CompositorRequest::CloseFocusedWindow => text("kill".to_owned()),
            CompositorRequest::FocusWorkspace(workspace) => workspace_name(*workspace)
                .map_or(SwayCommand::Unsupported, |name| {
                    text(format!("workspace {}", quoted_workspace(&name)))
                }),
            CompositorRequest::MoveWindowToWorkspace {
                window,
                workspace,
                focus_follow,
            } => workspace_name(*workspace).map_or(SwayCommand::Unsupported, |name| {
                let target = quoted_workspace(&name);
                let moved = format!("[con_id={window}] move container to workspace {target}");
                text(match focus_follow {
                    FocusFollow::FollowWindow => {
                        format!("{moved}; workspace {target}; [con_id={window}] focus")
                    }
                    FocusFollow::StayOnCurrent => moved,
                })
            }),
            CompositorRequest::FocusLeft => text("focus left".to_owned()),
            CompositorRequest::FocusRight => text("focus right".to_owned()),
            CompositorRequest::FocusUp => text("focus up".to_owned()),
            CompositorRequest::FocusDown => text("focus down".to_owned()),
            CompositorRequest::MoveLeft => text("move left".to_owned()),
            CompositorRequest::MoveRight => text("move right".to_owned()),
            CompositorRequest::FocusWorkspaceUp => text("workspace prev_on_output".to_owned()),
            CompositorRequest::FocusWorkspaceDown => text("workspace next_on_output".to_owned()),
            CompositorRequest::MoveFocusedWindowToWorkspaceUp => text(
                "move container to workspace prev_on_output; workspace prev_on_output".to_owned(),
            ),
            CompositorRequest::MoveFocusedWindowToWorkspaceDown => text(
                "move container to workspace next_on_output; workspace next_on_output".to_owned(),
            ),
            CompositorRequest::PowerOffMonitors => text("output * power off".to_owned()),
            CompositorRequest::Quit => text("exit".to_owned()),
            CompositorRequest::ReloadConfig => text("reload".to_owned()),
            CompositorRequest::Spawn(launch) => SwayCommand::Launch(launch.clone()),
            CompositorRequest::MoveWorkspaceToIndex { .. }
            | CompositorRequest::MoveNamedWorkspaceToIndex { .. }
            | CompositorRequest::MoveFocusedColumnToIndex(_)
            | CompositorRequest::RetagWindow { .. }
            | CompositorRequest::FocusPreviousWindow
            | CompositorRequest::ToggleOverview
            | CompositorRequest::MaximizeFocused
            | CompositorRequest::CenterFocused => SwayCommand::Unsupported,
        }
    }
}

pub(crate) fn referenced_workspace(request: &CompositorRequest) -> Option<WorkspaceId> {
    match request {
        CompositorRequest::FocusWorkspace(workspace)
        | CompositorRequest::MoveWindowToWorkspace { workspace, .. } => Some(*workspace),
        _ => None,
    }
}

pub(crate) async fn sway_workspace_name(
    connection: &mut SwayIpcConnection,
    workspace: WorkspaceId,
) -> Fallible<Option<String>> {
    let workspaces: Vec<Workspace> = connection.request(CommandType::GetWorkspaces, "").await?;
    Ok(workspaces
        .into_iter()
        .find(|listed| WorkspaceId::from(SwayNodeId::from(listed.id)) == workspace)
        .map(|listed| listed.name))
}
