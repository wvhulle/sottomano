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
    let Some(rest) = shell.title.strip_prefix(prompt_title.as_str()) else {
        return ShellTitle::ProgramTitle;
    };
    match rest.strip_prefix(NUSHELL_COMMAND_SEPARATOR) {
        Some(command) => ShellTitle::RunningCommand(command),
        None => ShellTitle::ProgramTitle,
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
