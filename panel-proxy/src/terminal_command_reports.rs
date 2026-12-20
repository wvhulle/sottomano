use std::time::Duration;

use crate::bus_contract::ControlCallRefusal;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellPlace {
    pub shell: String,
    pub cwd: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FinishedCommand {
    pub command_line: String,
    pub exit_code: i32,
    pub duration: Duration,
}

#[zbus::proxy(
    interface = "work.sottomano.TerminalCommandReports1",
    default_service = "work.sottomano",
    default_path = "/work/sottomano/TerminalCommandReports"
)]
pub trait TerminalCommandReports1 {
    fn report_prompt(&self, shell: &str, cwd: &str) -> Result<(), ControlCallRefusal>;

    fn report_command_started(
        &self,
        shell: &str,
        cwd: &str,
        command_line: &str,
    ) -> Result<(), ControlCallRefusal>;

    fn report_command_finished(
        &self,
        shell: &str,
        cwd: &str,
        command_line: &str,
        exit_code: i32,
        duration: Duration,
    ) -> Result<(), ControlCallRefusal>;
}
