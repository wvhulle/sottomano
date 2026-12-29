mod commands;

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use sottomano_bus_contract::{
    browser_page_reports::NewWindowPage,
    bus_contract::ControlCallRefusal,
    session_bus_reach::{SessionBusReach, reach_session_bus},
};

use self::commands::{
    appearance::AppearanceArguments,
    browser_open::{open_browser_beside_focus, reopen_browser_window},
    close::CloseArguments,
    menu_hints::MenuHintsArguments,
    notify::{NotifyArguments, NotifyFailure},
    quiet::{QuietArguments, QuietFailure},
    shell_report::{ShellReportArguments, ShellReportFailure},
    terminal_open::open_terminal_beside_focus,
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
    #[command(about = "Browser windows.")]
    Browser {
        #[command(subcommand)]
        browser_action: BrowserAction,
    },
    #[command(about = "Show a toast anchored to the window that runs this command.")]
    Notify(Box<NotifyArguments>),
    #[command(about = "Close the toasts a program sent with a tag.")]
    Close(CloseArguments),
    #[command(
        about = "Quiet mode: hold toasts back for a while, while a command runs, or on schedule."
    )]
    Quiet(QuietArguments),
    #[command(
        about = "Color scheme: switch dark or light, toggle switching at sunrise and sunset, or \
                 print the status."
    )]
    Appearance(AppearanceArguments),
    #[command(about = "Panel menus: show or hide the letters that open them from the keyboard.")]
    Menus(MenuHintsArguments),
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
                 terminal. Exits with status 1 when no sottomano shell is running."
    )]
    Open,
}

#[derive(Debug, Subcommand)]
enum BrowserAction {
    #[command(
        about = "Open a browser window like the last focused one, in its container and private \
                 mode, on the given address when one is named. Exits with status 1 when no \
                 sottomano shell is running."
    )]
    Open { url: Option<String> },
    #[command(
        about = "Reopen the browser window that was closed last. Exits with status 1 when no \
                 sottomano shell is running."
    )]
    Reopen,
}

#[derive(Debug, thiserror::Error)]
enum ControlFailure {
    #[error("session bus: {0}")]
    Bus(#[from] zbus::Error),
    #[error("panel refused: {0}")]
    Refused(#[from] ControlCallRefusal),
    #[error("{0}")]
    ShellReport(#[from] ShellReportFailure),
    #[error("{0}")]
    Notify(#[from] NotifyFailure),
    #[error("{0}")]
    Quiet(#[from] QuietFailure),
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<ExitCode, ControlFailure> {
    let command_line = ControlCommandLine::parse();
    let connection = match reach_session_bus().await? {
        SessionBusReach::Reached(connection) => connection,
        SessionBusReach::Absent => {
            return Ok(match command_line.area {
                ControlArea::Terminal { .. } | ControlArea::Browser { .. } => ExitCode::FAILURE,
                ControlArea::Shell { .. }
                | ControlArea::Notify(_)
                | ControlArea::Close(_)
                | ControlArea::Quiet(_)
                | ControlArea::Appearance(_)
                | ControlArea::Menus(_) => ExitCode::SUCCESS,
            });
        }
    };
    match command_line.area {
        ControlArea::Shell {
            shell_action: ShellAction::Report(report),
        } => report.send(&connection).await?,
        ControlArea::Terminal {
            terminal_action: TerminalAction::Open,
        } => return Ok(open_terminal_beside_focus(&connection).await?),
        ControlArea::Browser {
            browser_action: BrowserAction::Open { url },
        } => {
            let page = match url {
                Some(url) => NewWindowPage::Address { url },
                None => NewWindowPage::Blank,
            };
            return Ok(open_browser_beside_focus(&connection, page).await?);
        }
        ControlArea::Browser {
            browser_action: BrowserAction::Reopen,
        } => return Ok(reopen_browser_window(&connection).await?),
        ControlArea::Notify(notify) => notify.send(&connection).await?,
        ControlArea::Close(close) => close.send(&connection).await?,
        ControlArea::Quiet(quiet) => return Ok(quiet.send(&connection).await?),
        ControlArea::Appearance(appearance) => appearance.send(&connection).await?,
        ControlArea::Menus(menus) => menus.send(&connection).await?,
    }
    Ok(ExitCode::SUCCESS)
}
