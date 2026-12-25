use std::{ffi::OsString, io, path::Path, process::Command};

use sottomano_system_ids::ProcessId;

use super::{WindowOpening, terminal_executable};
use crate::finished_commands::successful_stdout;

pub(super) const GHOSTTY_APP_ID: &str = "com.mitchellh.ghostty";
pub(super) const GHOSTTY_PROGRAM: &str = "ghostty";

pub(super) fn open_window(
    ghostty_pid: ProcessId,
    working_directory: &Path,
) -> io::Result<WindowOpening> {
    let mut directory_argument = OsString::from("--working-directory=");
    directory_argument.push(working_directory);
    successful_stdout(
        GHOSTTY_PROGRAM,
        Command::new(terminal_executable(ghostty_pid)?)
            .arg("+new-window")
            .arg(directory_argument)
            .output(),
    )
    .map_err(io::Error::other)?;
    Ok(WindowOpening::JoinedRunningTerminal)
}
