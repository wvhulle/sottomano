use std::path::Path;

use super::shell_prompt_title::{ForegroundProgram, ShellState, ShellTitle, ShellTitleFormat};
use crate::desktop_windows_apps::project_directory_labels::project_relative_directory;

const SSH_VALUE_FLAGS: [&str; 20] = [
    "-b", "-c", "-D", "-E", "-e", "-F", "-I", "-i", "-J", "-L", "-l", "-m", "-O", "-o", "-p", "-Q",
    "-R", "-S", "-W", "-w",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalShellLabel {
    pub working_location: WorkingLocation,
    pub foreground_activity: ForegroundActivity,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkingLocation {
    LocalDirectory(String),
    RemoteHost(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForegroundProgramName {
    Identified(String),
    Unidentified,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForegroundActivity {
    ShellPrompt {
        shell_name: String,
    },
    ShellCommand {
        command_line: String,
        program_name: ForegroundProgramName,
    },
    ProgramTitle {
        title: String,
        program_name: ForegroundProgramName,
    },
}

impl WorkingLocation {
    #[must_use]
    pub fn display_text(&self) -> &str {
        match self {
            WorkingLocation::LocalDirectory(directory) => directory,
            WorkingLocation::RemoteHost(host) => host,
        }
    }
}

impl ForegroundActivity {
    #[must_use]
    pub fn display_text(&self) -> &str {
        match self {
            ForegroundActivity::ShellPrompt { shell_name } => shell_name,
            ForegroundActivity::ShellCommand { command_line, .. } => command_line,
            ForegroundActivity::ProgramTitle { title, .. } => title,
        }
    }

    #[must_use]
    pub fn program_name(&self) -> Option<&str> {
        match self {
            ForegroundActivity::ShellPrompt { shell_name } => Some(shell_name),
            ForegroundActivity::ShellCommand {
                program_name: ForegroundProgramName::Identified(program_name),
                ..
            }
            | ForegroundActivity::ProgramTitle {
                program_name: ForegroundProgramName::Identified(program_name),
                ..
            } => Some(program_name),
            ForegroundActivity::ShellCommand {
                command_line,
                program_name: ForegroundProgramName::Unidentified,
            } => command_line.split_whitespace().next(),
            ForegroundActivity::ProgramTitle {
                program_name: ForegroundProgramName::Unidentified,
                ..
            } => None,
        }
    }
}

pub struct ActiveTerminalShell<'terminal> {
    pub shell: ShellState<'terminal>,
    pub shell_name: &'terminal str,
}

impl ActiveTerminalShell<'_> {
    pub fn window_label(&self) -> TerminalShellLabel {
        let foreground_command = match self.shell.foreground_program {
            ForegroundProgram::Running(command) => Some(command),
            ForegroundProgram::NoForegroundProgram => None,
        };
        let program_name = foreground_command.and_then(program_name).map_or(
            ForegroundProgramName::Unidentified,
            ForegroundProgramName::Identified,
        );
        let title_format = ShellTitleFormat::from(self.shell_name);
        let foreground_activity = match title_format.read(&self.shell) {
            ShellTitle::IdlePrompt => ForegroundActivity::ShellPrompt {
                shell_name: self.shell_name.to_owned(),
            },
            ShellTitle::RunningCommand(command_line) => ForegroundActivity::ShellCommand {
                command_line: command_line.to_owned(),
                program_name,
            },
            ShellTitle::ProgramTitle => ForegroundActivity::ProgramTitle {
                title: self.shell.title.to_owned(),
                program_name,
            },
        };
        let remote_host = foreground_command
            .and_then(ssh_destination_arguments)
            .and_then(ssh_destination_host);
        let working_location = match remote_host {
            Some(host) => WorkingLocation::RemoteHost(host),
            None => WorkingLocation::LocalDirectory(project_relative_directory(
                self.shell.cwd,
                self.shell.home,
            )),
        };
        TerminalShellLabel {
            working_location,
            foreground_activity,
        }
    }
}

#[must_use]
pub fn program_name(cmdline: &[String]) -> Option<String> {
    let program = cmdline.first()?;
    let file_name = Path::new(program).file_name()?.to_str()?;
    let undotted = file_name.strip_prefix('.').unwrap_or(file_name);
    Some(
        undotted
            .strip_suffix("-wrapped")
            .unwrap_or(undotted)
            .to_owned(),
    )
}

fn ssh_destination_arguments(cmdline: &[String]) -> Option<&[String]> {
    let (_, arguments) = cmdline.split_first()?;
    match program_name(cmdline)?.as_str() {
        "ssh" => Some(arguments),
        "kitten" => (arguments.first()? == "ssh").then(|| &arguments[1..]),
        _ => None,
    }
}

fn ssh_destination_host(arguments: &[String]) -> Option<String> {
    let (argument, rest) = arguments.split_first()?;
    if SSH_VALUE_FLAGS.contains(&argument.as_str()) {
        return ssh_destination_host(rest.get(1..)?);
    }
    if argument.starts_with('-') {
        return ssh_destination_host(rest);
    }
    let host = argument.rsplit('@').next()?;
    Some(host.to_owned())
}
