use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

use tokio::process::Command;

use crate::{
    compositor_requests::CompositorRequestFailure,
    program_launches::{LaunchDirectory, ProgramLaunch},
};

const USER_SERVICE_ARGUMENTS: [&str; 4] = ["--user", "--quiet", "--collect", "--slice=app.slice"];

fn systemd_run_arguments(launch: &ProgramLaunch) -> Vec<String> {
    let directory_argument = match &launch.working_directory {
        LaunchDirectory::CompositorDefault => Vec::new(),
        LaunchDirectory::At(directory) => {
            vec![format!("--working-directory={}", directory.display())]
        }
    };
    USER_SERVICE_ARGUMENTS
        .map(String::from)
        .into_iter()
        .chain(directory_argument)
        .chain(["--".to_owned()])
        .chain(launch.command_line())
        .collect()
}

pub async fn launch_in_user_service(
    launch: &ProgramLaunch,
) -> Result<(), CompositorRequestFailure> {
    let resolved_launch = launch.resolved()?;
    let request = format!("launch {}", resolved_launch.program.display());
    let output = Command::new("systemd-run")
        .args(systemd_run_arguments(&resolved_launch))
        .output()
        .await
        .map_err(|launch_error| CompositorRequestFailure::Unreachable {
            request: request.clone(),
            reason: format!("systemd-run did not start: {launch_error}"),
        })?;
    if output.status.success() {
        return Ok(());
    }
    Err(CompositorRequestFailure::Rejected {
        request,
        reason: OsStr::from_bytes(&output.stderr)
            .display()
            .to_string()
            .trim()
            .to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::systemd_run_arguments;
    use crate::program_launches::{LaunchDirectory, ProgramLaunch};

    fn trailing_arguments(working_directory: LaunchDirectory) -> Vec<String> {
        let launch = ProgramLaunch {
            working_directory,
            ..ProgramLaunch::new("/bin/foot", ["--maximized".to_owned()])
        };
        systemd_run_arguments(&launch).split_off(4)
    }

    #[test]
    fn an_unspecified_directory_is_left_to_systemd() {
        assert_eq!(
            trailing_arguments(LaunchDirectory::CompositorDefault),
            ["--", "/bin/foot", "--maximized"]
        );
    }

    #[test]
    fn a_chosen_directory_is_passed_to_systemd() {
        assert_eq!(
            trailing_arguments(LaunchDirectory::At(PathBuf::from("/tmp"))),
            ["--working-directory=/tmp", "--", "/bin/foot", "--maximized"]
        );
    }
}
