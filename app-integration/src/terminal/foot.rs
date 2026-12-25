use std::{io, path::Path, process::Command};

use procfs::process::Process;
use sottomano_system_ids::ProcessId;

use super::{WindowOpening, terminal_executable};
use crate::finished_commands::successful_stdout;

pub(super) const FOOT_APP_ID: &str = "foot";
pub(super) const FOOT_PROGRAM: &str = "foot";

const CLIENT_BINARY: &str = "footclient";

#[derive(Debug, Clone, PartialEq, Eq)]
enum FootHosting {
    SingleWindow,
    ServerAtDefaultSocket,
    ServerAtSocket(String),
}

fn foot_hosting(command_line: &[String]) -> FootHosting {
    command_line
        .iter()
        .skip(1)
        .take_while(|argument| argument.starts_with('-'))
        .find_map(|argument| {
            if argument == "--server" {
                return Some(FootHosting::ServerAtDefaultSocket);
            }
            let socket = argument
                .strip_prefix("--server=")
                .or_else(|| argument.strip_prefix("-s"))?;
            if socket.contains('/') {
                Some(FootHosting::ServerAtSocket(socket.to_owned()))
            } else {
                Some(FootHosting::ServerAtDefaultSocket)
            }
        })
        .unwrap_or(FootHosting::SingleWindow)
}

pub(super) fn open_window(
    foot_pid: ProcessId,
    working_directory: &Path,
) -> io::Result<WindowOpening> {
    let command_line = Process::try_from(foot_pid)
        .and_then(|foot| foot.cmdline())
        .map_err(io::Error::other)?;
    let mut client = Command::new(terminal_executable(foot_pid)?.with_file_name(CLIENT_BINARY));
    match foot_hosting(&command_line) {
        FootHosting::SingleWindow => return Ok(WindowOpening::NeedsNewProcess),
        FootHosting::ServerAtDefaultSocket => {}
        FootHosting::ServerAtSocket(socket) => {
            client.arg(format!("--server-socket={socket}"));
        }
    }
    successful_stdout(
        CLIENT_BINARY,
        client
            .args(["--no-wait", "--working-directory"])
            .arg(working_directory)
            .output(),
    )
    .map_err(io::Error::other)?;
    Ok(WindowOpening::JoinedRunningTerminal)
}

#[cfg(test)]
mod tests {
    use super::{FootHosting, foot_hosting};

    fn parsed_hosting(command_line: &str) -> FootHosting {
        let arguments: Vec<String> = command_line
            .split_whitespace()
            .map(ToOwned::to_owned)
            .collect();
        foot_hosting(&arguments)
    }

    #[test]
    fn a_plain_foot_hosts_a_single_window() {
        assert_eq!(parsed_hosting("foot"), FootHosting::SingleWindow);
        assert_eq!(parsed_hosting("foot sh -s"), FootHosting::SingleWindow);
    }

    #[test]
    fn a_server_without_a_path_listens_on_the_default_socket() {
        assert_eq!(
            parsed_hosting("foot --server"),
            FootHosting::ServerAtDefaultSocket
        );
        assert_eq!(
            parsed_hosting("foot --server=3"),
            FootHosting::ServerAtDefaultSocket
        );
        assert_eq!(
            parsed_hosting("foot -s"),
            FootHosting::ServerAtDefaultSocket
        );
    }

    #[test]
    fn a_server_with_a_path_listens_there() {
        assert_eq!(
            parsed_hosting("foot --server=/run/foot.sock"),
            FootHosting::ServerAtSocket("/run/foot.sock".to_owned())
        );
    }
}
