use std::{path::PathBuf, time::Duration};

use clap::{Args, Subcommand};
use jiff::SignedDuration;
use sottomano_ctl::shell_integration::{FinishedCommand, ShellIntegrationProxy, ShellPlace};
use zbus::{Connection, proxy::CacheProperties};

use crate::session_bus_reach::panel_delivery;

#[derive(Debug, Args)]
pub struct ShellReportArguments {
    #[arg(
        long,
        help = "Name of the reporting shell, such as nu, bash, zsh or fish."
    )]
    shell: String,
    #[arg(long, help = "The shell's working directory.")]
    cwd: PathBuf,
    #[command(subcommand)]
    phase: ShellPhase,
}

#[derive(Debug, Subcommand)]
enum ShellPhase {
    #[command(about = "The shell shows its prompt and no command ran since the last prompt.")]
    Prompt,
    #[command(about = "The shell starts running a command line.")]
    Started { command_line: String },
    #[command(about = "A command line finished and the shell shows its prompt again.")]
    Finished {
        #[arg(long, allow_hyphen_values = true)]
        exit_code: i32,
        #[arg(long, help = "How long the command ran, such as 1500ms or 2m 3s.")]
        duration: SignedDuration,
        command_line: String,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum ShellReportFailure {
    #[error("session bus: {0}")]
    Bus(#[from] zbus::Error),
    #[error("command duration: {0}")]
    Duration(#[from] jiff::Error),
}

impl ShellReportArguments {
    pub async fn send(self, connection: &Connection) -> Result<(), ShellReportFailure> {
        let shell_integration = ShellIntegrationProxy::builder(connection)
            .cache_properties(CacheProperties::No)
            .build()
            .await?;
        let place = ShellPlace {
            shell: self.shell,
            cwd: self.cwd.display().to_string(),
        };
        match self.phase {
            ShellPhase::Prompt => {
                panel_delivery(shell_integration.report_prompt(place).await)?;
            }
            ShellPhase::Started { command_line } => {
                panel_delivery(
                    shell_integration
                        .report_command_started(place, &command_line)
                        .await,
                )?;
            }
            ShellPhase::Finished {
                exit_code,
                duration,
                command_line,
            } => {
                let finished = FinishedCommand {
                    command_line,
                    exit_code,
                    duration: Duration::try_from(duration.abs())?,
                };
                panel_delivery(
                    shell_integration
                        .report_command_finished(place, finished)
                        .await,
                )?;
            }
        }
        Ok(())
    }
}
