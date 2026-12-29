use std::{path::PathBuf, time::Duration};

use clap::{Args, Subcommand};
use jiff::SignedDuration;
use sottomano_bus_contract::{
    bus_contract::ControlCallRefusal, session_bus_reach::panel_delivery,
    terminal_command_reports::TerminalCommandReports1Proxy,
};
use zbus::{Connection, proxy::CacheProperties};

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
    #[error("panel refused: {0}")]
    Refused(#[from] ControlCallRefusal),
    #[error("command duration: {0}")]
    Duration(#[from] jiff::Error),
}

impl ShellReportArguments {
    pub async fn send(self, connection: &Connection) -> Result<(), ShellReportFailure> {
        let command_reports = TerminalCommandReports1Proxy::builder(connection)
            .cache_properties(CacheProperties::No)
            .build()
            .await?;
        let cwd = self.cwd.display().to_string();
        match self.phase {
            ShellPhase::Prompt => {
                panel_delivery(command_reports.report_prompt(&self.shell, &cwd).await)?;
            }
            ShellPhase::Started { command_line } => {
                panel_delivery(
                    command_reports
                        .report_command_started(&self.shell, &cwd, &command_line)
                        .await,
                )?;
            }
            ShellPhase::Finished {
                exit_code,
                duration,
                command_line,
            } => {
                panel_delivery(
                    command_reports
                        .report_command_finished(
                            &self.shell,
                            &cwd,
                            &command_line,
                            exit_code,
                            Duration::try_from(duration.abs())?,
                        )
                        .await,
                )?;
            }
        }
        Ok(())
    }
}
