use std::collections::BTreeSet;

use sottomano_compositor_model::{
    compositor_ids::{WindowId, WorkspaceId},
    compositor_requests::{CompositorRequest, CompositorRequestFailure, FocusFollow},
    program_launches::ProgramLaunch,
};

use crate::{
    hyprland_lua_syntax::{LuaCall, LuaField, LuaValue},
    hyprland_socket_connection::hyprland_request,
    hyprland_workspace_identity::RegularHyprlandWorkspace,
};

const HYPRLAND_ACCEPTED_REPLY: &str = "ok";

pub(crate) enum HyprlandDispatch {
    Dispatcher(LuaCall),
    Evaluation(Vec<LuaCall>),
    Command(&'static str),
    Launch(ProgramLaunch),
    WorkspaceGone,
    Unsupported,
}

fn window_selector(window: WindowId) -> LuaValue {
    LuaValue::from(format!("address:0x{:x}", u64::from(window)))
}

fn workspace_selector(workspace: &RegularHyprlandWorkspace) -> LuaValue {
    match workspace {
        RegularHyprlandWorkspace::Numbered { number } => LuaValue::from(u64::from(*number)),
        RegularHyprlandWorkspace::Addressed { address } => {
            LuaValue::from(format!("name:{address}"))
        }
    }
}

fn dispatcher_call(
    dispatcher_path: &[&'static str],
    arguments: impl IntoIterator<Item = LuaValue>,
) -> LuaCall {
    LuaCall::new(
        ["hl", "dsp"]
            .into_iter()
            .chain(dispatcher_path.iter().copied()),
        arguments,
    )
}

fn dispatched(dispatcher_path: &[&'static str], options: Vec<LuaField>) -> HyprlandDispatch {
    HyprlandDispatch::Dispatcher(dispatcher_call(dispatcher_path, [LuaValue::from(options)]))
}

fn window_retagging(
    window: WindowId,
    untagged_names: &BTreeSet<String>,
    tagged_names: &BTreeSet<String>,
) -> HyprlandDispatch {
    let signed_tags = untagged_names
        .iter()
        .map(|tag| format!("-{tag}"))
        .chain(tagged_names.iter().map(|tag| format!("+{tag}")));
    HyprlandDispatch::Evaluation(
        signed_tags
            .map(|signed_tag| {
                dispatcher_call(
                    &["window", "tag"],
                    [LuaValue::from(vec![
                        LuaField::new("tag", signed_tag),
                        LuaField::new("window", window_selector(window)),
                    ])],
                )
            })
            .map(|dispatcher| LuaCall::new(["hl", "dispatch"], [LuaValue::from(dispatcher)]))
            .collect(),
    )
}

impl HyprlandDispatch {
    pub(crate) fn new(
        request: &CompositorRequest,
        mut listed_workspace: impl FnMut(WorkspaceId) -> Option<RegularHyprlandWorkspace>,
    ) -> Self {
        match request {
            CompositorRequest::FocusWindow(window) => dispatched(
                &["focus"],
                vec![LuaField::new("window", window_selector(*window))],
            ),
            CompositorRequest::CloseWindow(window) => dispatched(
                &["window", "close"],
                vec![LuaField::new("window", window_selector(*window))],
            ),
            CompositorRequest::CloseFocusedWindow => {
                HyprlandDispatch::Dispatcher(dispatcher_call(&["window", "close"], []))
            }
            CompositorRequest::FocusWorkspace(workspace_key) => {
                let Some(workspace) = listed_workspace(*workspace_key) else {
                    return HyprlandDispatch::WorkspaceGone;
                };
                dispatched(
                    &["focus"],
                    vec![LuaField::new("workspace", workspace_selector(&workspace))],
                )
            }
            CompositorRequest::MoveWindowToWorkspace {
                window,
                workspace: workspace_key,
                focus_follow,
            } => {
                let Some(workspace) = listed_workspace(*workspace_key) else {
                    return HyprlandDispatch::WorkspaceGone;
                };
                dispatched(
                    &["window", "move"],
                    vec![
                        LuaField::new("workspace", workspace_selector(&workspace)),
                        LuaField::new("follow", *focus_follow == FocusFollow::FollowWindow),
                        LuaField::new("window", window_selector(*window)),
                    ],
                )
            }
            CompositorRequest::FocusLeft => {
                dispatched(&["focus"], vec![LuaField::new("direction", "left")])
            }
            CompositorRequest::FocusRight => {
                dispatched(&["focus"], vec![LuaField::new("direction", "right")])
            }
            CompositorRequest::FocusUp => {
                dispatched(&["focus"], vec![LuaField::new("direction", "up")])
            }
            CompositorRequest::FocusDown => {
                dispatched(&["focus"], vec![LuaField::new("direction", "down")])
            }
            CompositorRequest::MoveLeft => dispatched(
                &["window", "move"],
                vec![LuaField::new("direction", "left")],
            ),
            CompositorRequest::MoveRight => dispatched(
                &["window", "move"],
                vec![LuaField::new("direction", "right")],
            ),
            CompositorRequest::FocusWorkspaceUp => {
                dispatched(&["focus"], vec![LuaField::new("workspace", "m-1")])
            }
            CompositorRequest::FocusWorkspaceDown => {
                dispatched(&["focus"], vec![LuaField::new("workspace", "m+1")])
            }
            CompositorRequest::MoveFocusedWindowToWorkspaceUp => {
                dispatched(&["window", "move"], vec![LuaField::new("workspace", "m-1")])
            }
            CompositorRequest::MoveFocusedWindowToWorkspaceDown => {
                dispatched(&["window", "move"], vec![LuaField::new("workspace", "m+1")])
            }
            CompositorRequest::FocusPreviousWindow => {
                dispatched(&["focus"], vec![LuaField::new("last", true)])
            }
            CompositorRequest::MaximizeFocused => dispatched(
                &["window", "fullscreen"],
                vec![LuaField::new("mode", "maximized")],
            ),
            CompositorRequest::CenterFocused => {
                HyprlandDispatch::Dispatcher(dispatcher_call(&["window", "center"], []))
            }
            CompositorRequest::PowerOffMonitors => {
                dispatched(&["dpms"], vec![LuaField::new("action", "off")])
            }
            CompositorRequest::Quit => HyprlandDispatch::Dispatcher(dispatcher_call(&["exit"], [])),
            CompositorRequest::ReloadConfig => HyprlandDispatch::Command("reload"),
            CompositorRequest::Spawn(launch) => HyprlandDispatch::Launch(launch.clone()),
            CompositorRequest::ToggleOverview => HyprlandDispatch::Evaluation(vec![LuaCall::new(
                ["hl", "plugin", "hyprexpo", "expo"],
                [LuaValue::from("toggle")],
            )]),
            CompositorRequest::RetagWindow {
                window,
                untagged_names,
                tagged_names,
            } => window_retagging(*window, untagged_names, tagged_names),
            CompositorRequest::MoveWorkspaceToIndex { .. }
            | CompositorRequest::MoveNamedWorkspaceToIndex { .. }
            | CompositorRequest::MoveFocusedColumnToIndex(_) => HyprlandDispatch::Unsupported,
        }
    }
}

pub(crate) async fn hyprland_command_accepted(
    command: String,
) -> Result<(), CompositorRequestFailure> {
    let reply = hyprland_request(&command).await.map_err(|request_error| {
        CompositorRequestFailure::Unreachable {
            request: command.clone(),
            reason: request_error.to_string(),
        }
    })?;
    if reply.trim() == HYPRLAND_ACCEPTED_REPLY {
        Ok(())
    } else {
        Err(CompositorRequestFailure::Rejected {
            request: command,
            reason: reply.trim().to_owned(),
        })
    }
}

pub(crate) fn referenced_workspace_key(request: &CompositorRequest) -> Option<WorkspaceId> {
    match request {
        CompositorRequest::FocusWorkspace(workspace_key)
        | CompositorRequest::MoveWindowToWorkspace {
            workspace: workspace_key,
            ..
        } => Some(*workspace_key),
        _ => None,
    }
}
