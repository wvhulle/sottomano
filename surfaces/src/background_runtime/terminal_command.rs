use sottomano_compositor_model::compositor_requests::CompositorRequest;
use sottomano_toml_config::Config;

#[derive(Debug, Clone)]
pub struct TerminalCommand {
    command: Vec<String>,
}

impl TerminalCommand {
    pub const JOURNAL_PRESS_HINT: &str = "open the journal in a terminal";

    #[must_use]
    pub fn journal(config: &Config, journalctl_args: Vec<String>) -> Self {
        Self::running(
            config,
            ["journalctl".to_string()]
                .into_iter()
                .chain(journalctl_args),
        )
    }

    pub fn running(config: &Config, program_and_args: impl IntoIterator<Item = String>) -> Self {
        Self {
            command: config
                .launched_programs
                .terminal_command_prefix
                .iter()
                .cloned()
                .chain(program_and_args)
                .collect(),
        }
    }
}

impl From<TerminalCommand> for CompositorRequest {
    fn from(terminal: TerminalCommand) -> Self {
        CompositorRequest::Spawn(terminal.command)
    }
}
