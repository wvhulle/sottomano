use std::path::Path;

use crate::desktop_windows_apps::project_directory_labels::home_abbreviated_path;

const NUSHELL_COMMAND_SEPARATOR: &str = "> ";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellTitleFormat {
    Nushell,
    AnyShell,
}

impl From<&str> for ShellTitleFormat {
    fn from(shell_name: &str) -> Self {
        match shell_name {
            "nu" => ShellTitleFormat::Nushell,
            _ => ShellTitleFormat::AnyShell,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellTitle<'terminal> {
    IdlePrompt,
    RunningCommand(&'terminal str),
    ProgramTitle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptPresence {
    AtPrompt,
    AwayFromPrompt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForegroundProgram<'terminal> {
    NoForegroundProgram,
    Running(&'terminal [String]),
}

pub struct ShellState<'terminal> {
    pub title: &'terminal str,
    pub cwd: &'terminal Path,
    pub home: &'terminal Path,
    pub prompt_presence: PromptPresence,
    pub reported_command_line: &'terminal str,
    pub foreground_program: ForegroundProgram<'terminal>,
}

impl ShellTitleFormat {
    pub fn read<'terminal>(self, shell: &ShellState<'terminal>) -> ShellTitle<'terminal> {
        match self {
            ShellTitleFormat::Nushell => read_nushell_title(shell),
            ShellTitleFormat::AnyShell => read_any_shell_title(shell),
        }
    }
}

fn read_nushell_title<'terminal>(shell: &ShellState<'terminal>) -> ShellTitle<'terminal> {
    let prompt_title = home_abbreviated_path(shell.cwd, shell.home);
    if shell.title == prompt_title {
        return ShellTitle::IdlePrompt;
    }
    let running_command = shell
        .title
        .strip_prefix(prompt_title.as_str())
        .and_then(|rest| rest.strip_prefix(NUSHELL_COMMAND_SEPARATOR));
    if let Some(command) = running_command {
        return ShellTitle::RunningCommand(command);
    }
    match shell.foreground_program {
        ForegroundProgram::NoForegroundProgram => ShellTitle::IdlePrompt,
        ForegroundProgram::Running(_) => ShellTitle::ProgramTitle,
    }
}

fn read_any_shell_title<'terminal>(shell: &ShellState<'terminal>) -> ShellTitle<'terminal> {
    if shell.prompt_presence == PromptPresence::AtPrompt
        || shell.foreground_program == ForegroundProgram::NoForegroundProgram
    {
        return ShellTitle::IdlePrompt;
    }
    if !shell.reported_command_line.is_empty() && shell.title == shell.reported_command_line {
        return ShellTitle::RunningCommand(shell.reported_command_line);
    }
    ShellTitle::ProgramTitle
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{ForegroundProgram, PromptPresence, ShellState, ShellTitle, ShellTitleFormat};

    fn nushell_titled<'terminal>(
        title: &'terminal str,
        foreground_program: ForegroundProgram<'terminal>,
    ) -> ShellTitle<'terminal> {
        ShellTitleFormat::Nushell.read(&ShellState {
            title,
            cwd: Path::new("/home/user/project"),
            home: Path::new("/home/user"),
            prompt_presence: PromptPresence::AwayFromPrompt,
            reported_command_line: "",
            foreground_program,
        })
    }

    #[test]
    fn a_fresh_shell_before_its_first_prompt_title_reads_as_the_prompt() {
        assert_eq!(
            nushell_titled("kitty", ForegroundProgram::NoForegroundProgram),
            ShellTitle::IdlePrompt
        );
    }

    #[test]
    fn a_foreign_title_with_a_foreground_program_reads_as_that_program() {
        let editor_command = ["hx".to_owned()];
        assert_eq!(
            nushell_titled("notes.md", ForegroundProgram::Running(&editor_command)),
            ShellTitle::ProgramTitle
        );
    }

    #[test]
    fn a_command_title_reads_as_the_running_command() {
        assert_eq!(
            nushell_titled(
                "~/project> cargo build",
                ForegroundProgram::NoForegroundProgram
            ),
            ShellTitle::RunningCommand("cargo build")
        );
    }
}
