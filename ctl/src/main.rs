mod notify_command;
mod notify_flags;
mod session_bus_reach;
mod shell_report_command;

use std::{error::Error, process::ExitCode};

use clap::{Parser, Subcommand};
use sottomano_ctl::shell_integration::ShellIntegrationProxy;
use zbus::proxy::CacheProperties;

use self::{
    notify_command::NotifyArguments,
    session_bus_reach::{SessionBusReach, panel_delivery, reach_session_bus},
    shell_report_command::ShellReportArguments,
};

#[derive(Debug, Parser)]
#[command(
    name = "sottomanoctl",
    version,
    about = "Control the running sottomano desktop shell over the session bus."
)]
struct ControlCommandLine {
    #[command(subcommand)]
    area: ControlArea,
}

#[derive(Debug, Subcommand)]
enum ControlArea {
    #[command(about = "Shell integration: report what an interactive shell is doing.")]
    Shell {
        #[command(subcommand)]
        shell_action: ShellAction,
    },
    #[command(about = "Terminal windows.")]
    Terminal {
        #[command(subcommand)]
        terminal_action: TerminalAction,
    },
    #[command(about = "Show a toast anchored to the window that runs this command.")]
    Notify(Box<NotifyArguments>),
}

#[derive(Debug, Subcommand)]
enum ShellAction {
    #[command(about = "Report the shell's prompt, a started command or a finished command.")]
    Report(ShellReportArguments),
}

#[derive(Debug, Subcommand)]
enum TerminalAction {
    #[command(
        about = "Open a terminal window in the working directory of the focused or last focused \
                 terminal."
    )]
    Open,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<ExitCode, Box<dyn Error>> {
    let command_line = ControlCommandLine::parse();
    let connection = match reach_session_bus().await? {
        SessionBusReach::Reached(connection) => connection,
        SessionBusReach::Absent => return Ok(ExitCode::SUCCESS),
    };
    match command_line.area {
        ControlArea::Shell {
            shell_action: ShellAction::Report(report),
        } => report.send(&connection).await?,
        ControlArea::Terminal {
            terminal_action: TerminalAction::Open,
        } => {
            let shell_integration = ShellIntegrationProxy::builder(&connection)
                .cache_properties(CacheProperties::No)
                .build()
                .await?;
            panel_delivery(shell_integration.open_terminal().await)?;
        }
        ControlArea::Notify(notify) => notify.send(&connection).await?,
    }
    Ok(ExitCode::SUCCESS)
}
