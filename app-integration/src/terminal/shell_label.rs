use std::{collections::HashMap, path::PathBuf};

use procfs::{ProcError, process::Process};
use sottomano_ctl::system_ids::ProcessId;

use crate::{
    project_directory::project_relative_directory,
    terminal::shell_reports::{ShellActivity, ShellReport},
};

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
pub enum ForegroundActivity {
    ShellPrompt { shell_name: String },
    ShellCommand { command_line: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportedShell {
    pub cwd: PathBuf,
    pub label: TerminalShellLabel,
}

#[derive(Debug, Clone, Default)]
pub struct ShellReports {
    pub home: PathBuf,
    pub by_shell: HashMap<ProcessId, ReportedShell>,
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
            ForegroundActivity::ShellCommand { command_line } => command_line,
        }
    }

    #[must_use]
    pub fn program_name(&self) -> Option<&str> {
        match self {
            ForegroundActivity::ShellPrompt { shell_name } => Some(shell_name),
            ForegroundActivity::ShellCommand { command_line } => {
                command_line.split_whitespace().next()
            }
        }
    }
}

impl ShellReports {
    pub fn forget_exited_shells(&mut self) {
        self.by_shell
            .retain(|&shell_pid, _| match Process::try_from(shell_pid) {
                Ok(_) => true,
                Err(ProcError::NotFound(_)) => false,
                Err(lookup_failure) => {
                    tracing::debug!(shell_pid = %shell_pid, error = %lookup_failure, "reported shell is unreadable");
                    true
                }
            });
    }

    #[must_use]
    pub fn terminal_label(&self, shell_pid: ProcessId) -> Option<TerminalShellLabel> {
        Some(self.by_shell.get(&shell_pid)?.label.clone())
    }

    pub fn record(&mut self, shell_pid: ProcessId, report: ShellReport) {
        let foreground_activity = match &report.activity {
            ShellActivity::AtPrompt => ForegroundActivity::ShellPrompt {
                shell_name: report.shell.clone(),
            },
            ShellActivity::Running { command_line } => ForegroundActivity::ShellCommand {
                command_line: command_line.clone(),
            },
        };
        let remote_host = match &report.activity {
            ShellActivity::Running { command_line } => ssh_destination_host(command_line),
            ShellActivity::AtPrompt => None,
        };
        let working_location = match remote_host {
            Some(host) => WorkingLocation::RemoteHost(host),
            None => {
                WorkingLocation::LocalDirectory(project_relative_directory(&report.cwd, &self.home))
            }
        };
        self.by_shell.insert(
            shell_pid,
            ReportedShell {
                cwd: report.cwd,
                label: TerminalShellLabel {
                    working_location,
                    foreground_activity,
                },
            },
        );
    }
}

fn ssh_destination_host(command_line: &str) -> Option<String> {
    let words: Vec<&str> = command_line.split_whitespace().collect();
    let (["ssh", destination_arguments @ ..] | ["kitten", "ssh", destination_arguments @ ..]) =
        words.as_slice()
    else {
        return None;
    };
    destination_host(destination_arguments)
}

fn destination_host(arguments: &[&str]) -> Option<String> {
    let (argument, rest) = arguments.split_first()?;
    if SSH_VALUE_FLAGS.contains(argument) {
        return destination_host(rest.get(1..)?);
    }
    if argument.starts_with('-') {
        return destination_host(rest);
    }
    let host = argument.rsplit('@').next()?;
    Some(host.to_owned())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use sottomano_ctl::system_ids::ProcessId;

    use super::{ForegroundActivity, ShellReports, WorkingLocation};
    use crate::terminal::shell_reports::{ShellActivity, ShellReport};

    const SHELL_PID: i32 = 4100;

    fn reports_with(activity: ShellActivity) -> ShellReports {
        let mut shell_reports = ShellReports {
            home: PathBuf::from("/home/user"),
            ..ShellReports::default()
        };
        shell_reports.record(
            ProcessId::try_from(SHELL_PID).unwrap(),
            ShellReport {
                shell: "nu".to_owned(),
                cwd: PathBuf::from("/home/user/project"),
                activity,
            },
        );
        shell_reports
    }

    #[test]
    fn a_shell_at_its_prompt_is_labelled_with_the_shell() {
        let label = reports_with(ShellActivity::AtPrompt)
            .terminal_label(ProcessId::try_from(SHELL_PID).unwrap())
            .unwrap();
        assert_eq!(label.foreground_activity.program_name(), Some("nu"));
        assert!(matches!(
            label.working_location,
            WorkingLocation::LocalDirectory(_)
        ));
    }

    #[test]
    fn a_running_command_names_its_first_word() {
        let label = reports_with(ShellActivity::Running {
            command_line: "cargo test --workspace".to_owned(),
        })
        .terminal_label(ProcessId::try_from(SHELL_PID).unwrap())
        .unwrap();
        assert_eq!(
            label.foreground_activity,
            ForegroundActivity::ShellCommand {
                command_line: "cargo test --workspace".to_owned()
            }
        );
        assert_eq!(label.foreground_activity.program_name(), Some("cargo"));
    }

    #[test]
    fn an_ssh_command_is_labelled_with_its_host() {
        let label = reports_with(ShellActivity::Running {
            command_line: "ssh -p 2222 admin@build-box".to_owned(),
        })
        .terminal_label(ProcessId::try_from(SHELL_PID).unwrap())
        .unwrap();
        assert_eq!(
            label.working_location,
            WorkingLocation::RemoteHost("build-box".to_owned())
        );
    }

    #[test]
    fn an_unreported_shell_has_no_label() {
        assert_eq!(
            reports_with(ShellActivity::AtPrompt).terminal_label(ProcessId::try_from(7).unwrap()),
            None
        );
    }
}
