use std::{ffi::OsStr, io, path::Path, process::Command};

use sottomano_system_ids::ProcessId;

use super::{WindowOpening, child_environment_variable, terminal_executable};
use crate::finished_commands::successful_stdout;

pub(super) const ALACRITTY_APP_ID: &str = "Alacritty";
pub(super) const ALACRITTY_PROGRAM: &str = "alacritty";

const SOCKET_VARIABLE: &str = "ALACRITTY_SOCKET";

pub(super) fn open_window(
    alacritty_pid: ProcessId,
    working_directory: &Path,
) -> io::Result<WindowOpening> {
    let socket = child_environment_variable(alacritty_pid, OsStr::new(SOCKET_VARIABLE))
        .ok_or_else(|| io::Error::other("alacritty exposes no socket to its shells"))?;
    successful_stdout(
        ALACRITTY_PROGRAM,
        Command::new(terminal_executable(alacritty_pid)?)
            .args(["msg", "--socket"])
            .arg(socket)
            .args(["create-window", "--working-directory"])
            .arg(working_directory)
            .output(),
    )
    .map_err(io::Error::other)?;
    Ok(WindowOpening::JoinedRunningTerminal)
}
