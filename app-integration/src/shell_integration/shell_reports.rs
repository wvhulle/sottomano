use std::path::PathBuf;

pub use sottomano_bus_contract::terminal_command_reports::FinishedCommand;
use sottomano_bus_contract::{
    browser_page_reports::NewWindowPage, terminal_command_reports::ShellPlace,
};
use sottomano_system_ids::ProcessId;

use crate::browser::firefox::firefox_tabs::FirefoxTab;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellActivity {
    AtPrompt,
    Running { command_line: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellReport {
    pub shell: String,
    pub cwd: PathBuf,
    pub activity: ShellActivity,
}

#[derive(Debug, Clone)]
pub enum ShellIntegrationEvent {
    Reported {
        shell_pid: ProcessId,
        report: ShellReport,
    },
    CommandFinished {
        shell_pid: ProcessId,
        report: ShellReport,
        finished: FinishedCommand,
    },
    TerminalRequested,
    BrowserRequested(NewWindowPage),
    BrowserReopenRequested,
    FirefoxTabsReported {
        browser_pid: ProcessId,
        reporter_bus_name: String,
        tabs: Vec<FirefoxTab>,
    },
    MenuHints(MenuHintRequest),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuHintRequest {
    Show,
    Hide,
}

impl ShellReport {
    #[must_use]
    pub fn new(place: ShellPlace, activity: ShellActivity) -> Self {
        Self {
            shell: place.shell,
            cwd: PathBuf::from(place.cwd),
            activity,
        }
    }
}
