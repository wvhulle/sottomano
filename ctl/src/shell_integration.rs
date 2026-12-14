use std::time::Duration;

use serde::{Deserialize, Serialize};
use zbus::zvariant::Type;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ShellPlace {
    pub shell: String,
    pub cwd: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct FinishedCommand {
    pub command_line: String,
    pub exit_code: i32,
    pub duration: Duration,
}

#[zbus::proxy(
    interface = "work.sottomano.Shell1",
    default_service = "work.sottomano",
    default_path = "/work/sottomano/Shell1"
)]
pub trait ShellIntegration {
    fn report_prompt(&self, place: ShellPlace) -> zbus::Result<()>;

    fn report_command_started(&self, place: ShellPlace, command_line: &str) -> zbus::Result<()>;

    fn report_command_finished(
        &self,
        place: ShellPlace,
        finished: FinishedCommand,
    ) -> zbus::Result<()>;

    fn open_terminal(&self) -> zbus::Result<()>;

    fn show_menu_hints(&self) -> zbus::Result<()>;

    fn hide_menu_hints(&self) -> zbus::Result<()>;
}
