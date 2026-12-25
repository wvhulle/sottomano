use sottomano_app_integration::finished_commands::successful_stdout;
use sottomano_compositor_model::program_launches::ProgramLaunch;
use tokio::process::Command;

use crate::sink_write_errors::GuestPowerError;

const VIRTUALBOX_MANAGER_PROGRAM: &str = "VBoxManage";

pub async fn press_virtualbox_power_button(machine_reference: &str) -> Result<(), GuestPowerError> {
    successful_stdout(
        VIRTUALBOX_MANAGER_PROGRAM,
        Command::new(VIRTUALBOX_MANAGER_PROGRAM)
            .args(["controlvm", machine_reference, "acpipowerbutton"])
            .output()
            .await,
    )?;
    Ok(())
}

#[must_use]
pub fn virtualbox_machine_launch(machine_uuid: String) -> ProgramLaunch {
    ProgramLaunch::new(
        VIRTUALBOX_MANAGER_PROGRAM,
        ["startvm".to_owned(), machine_uuid],
    )
}
