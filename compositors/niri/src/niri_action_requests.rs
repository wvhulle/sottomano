use niri_ipc::{Action, Request, WorkspaceReferenceArg, socket::Socket};
use sottomano_compositor_model::{
    compositor_backend::CompositorFeatureSupport,
    compositor_requests::{CompositorRequest, CompositorRequestFailure, FocusFollow},
    program_launches::{LaunchDirectory, ProgramLaunch},
};

fn spawned_command_line(launch: &ProgramLaunch) -> Vec<String> {
    match &launch.working_directory {
        LaunchDirectory::CompositorDefault => launch.command_line().collect(),
        LaunchDirectory::At(directory) => [
            "env".to_owned(),
            "-C".to_owned(),
            directory.display().to_string(),
        ]
        .into_iter()
        .chain(launch.command_line())
        .collect(),
    }
}

fn niri_actions(request: &CompositorRequest) -> Vec<Action> {
    let single_action = match request {
        CompositorRequest::RetagWindow {
            window,
            untagged_names,
            tagged_names,
        } => {
            return untagged_names
                .iter()
                .map(|label_name| Action::UnsetWindowLabel {
                    id: u64::from(*window),
                    name: label_name.clone(),
                })
                .chain(
                    tagged_names
                        .iter()
                        .map(|label_name| Action::SetWindowLabel {
                            id: u64::from(*window),
                            name: label_name.clone(),
                            value: None,
                        }),
                )
                .collect();
        }
        CompositorRequest::FocusWindow(window) => Action::FocusWindow {
            id: u64::from(*window),
        },
        CompositorRequest::CloseWindow(window) => Action::CloseWindow {
            id: Some(u64::from(*window)),
        },
        CompositorRequest::CloseFocusedWindow => Action::CloseWindow { id: None },
        CompositorRequest::FocusWorkspace(workspace) => Action::FocusWorkspace {
            reference: WorkspaceReferenceArg::Id(u64::from(*workspace)),
            skip_animation: false,
        },
        CompositorRequest::MoveWorkspaceToIndex { workspace, index } => {
            Action::MoveWorkspaceToIndex {
                index: *index,
                reference: Some(WorkspaceReferenceArg::Id(u64::from(*workspace))),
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
            window_id: Some(u64::from(*window)),
            reference: WorkspaceReferenceArg::Id(u64::from(*workspace)),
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
        CompositorRequest::FocusWorkspaceUp => Action::FocusWorkspaceUp {
            skip_animation: false,
        },
        CompositorRequest::FocusWorkspaceDown => Action::FocusWorkspaceDown {
            skip_animation: false,
        },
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
        CompositorRequest::Spawn(launch) => Action::Spawn {
            command: spawned_command_line(launch),
        },
        CompositorRequest::PowerOffMonitors => Action::PowerOffMonitors {},
        CompositorRequest::Quit => Action::Quit {
            skip_confirmation: true,
        },
        CompositorRequest::ReloadConfig => Action::LoadConfigFile { path: None },
    };
    vec![single_action]
}

pub fn send_niri_request(request: &CompositorRequest) -> Result<(), CompositorRequestFailure> {
    let sendable_request = match request {
        CompositorRequest::Spawn(launch) => CompositorRequest::Spawn(launch.resolved()?),
        other_request => other_request.clone(),
    };
    niri_actions(&sendable_request)
        .into_iter()
        .try_for_each(|action| {
            let sent =
                Socket::connect().and_then(|mut socket| socket.send(Request::Action(action)));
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
        })
}

pub fn niri_window_tagging_support() -> CompositorFeatureSupport {
    let unlabeling_absent_window = Action::UnsetWindowLabel {
        id: u64::MAX,
        name: "sottomano-heat-probe".to_owned(),
    };
    match Socket::connect()
        .and_then(|mut socket| socket.send(Request::Action(unlabeling_absent_window)))
    {
        Ok(Ok(_)) => CompositorFeatureSupport::Available,
        Ok(Err(rejection)) => {
            tracing::info!(
                reason = %rejection,
                "niri has no window labels; switch-heat borders need niri PR #3414, carried by the wvhulle/niri fork"
            );
            CompositorFeatureSupport::Missing
        }
        Err(connection_error) => {
            tracing::warn!(error = %connection_error, "niri window labeling probe failed");
            CompositorFeatureSupport::Missing
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use sottomano_compositor_model::program_launches::{LaunchDirectory, ProgramLaunch};

    use super::spawned_command_line;

    #[test]
    fn a_launch_without_a_directory_is_spawned_as_is() {
        let launch = ProgramLaunch::new("/bin/foot", ["--maximized".to_owned()]);
        assert_eq!(spawned_command_line(&launch), ["/bin/foot", "--maximized"]);
    }

    #[test]
    fn a_launch_in_a_directory_changes_into_it_first() {
        let launch = ProgramLaunch {
            working_directory: LaunchDirectory::At(PathBuf::from("/tmp")),
            ..ProgramLaunch::new("/bin/foot", [])
        };
        assert_eq!(
            spawned_command_line(&launch),
            ["env", "-C", "/tmp", "/bin/foot"]
        );
    }
}
