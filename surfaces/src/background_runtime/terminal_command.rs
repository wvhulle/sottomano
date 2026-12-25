use sottomano_compositor_model::{
    compositor_requests::CompositorRequest, program_launches::ProgramLaunch,
};
use sottomano_toml_config::Config;

#[derive(Debug, Clone)]
pub struct TerminalCommand {
    launch: ProgramLaunch,
}

impl TerminalCommand {
    pub const JOURNAL_PRESS_HINT: &str = "open the journal in a terminal";

    #[must_use]
    pub fn journal(config: &Config, journalctl_args: Vec<String>) -> Self {
        Self::running(config, ProgramLaunch::new("journalctl", journalctl_args))
    }

    #[must_use]
    pub fn running(config: &Config, launch: ProgramLaunch) -> Self {
        let [terminal_program, terminal_arguments @ ..] =
            config.launched_programs.terminal_command_prefix.as_slice()
        else {
            return Self { launch };
        };
        Self {
            launch: ProgramLaunch::new(
                terminal_program,
                terminal_arguments
                    .iter()
                    .cloned()
                    .chain(launch.command_line()),
            ),
        }
    }
}

impl From<TerminalCommand> for CompositorRequest {
    fn from(terminal: TerminalCommand) -> Self {
        CompositorRequest::Spawn(terminal.launch)
    }
}
