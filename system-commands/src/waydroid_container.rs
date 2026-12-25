use sottomano_app_integration::finished_commands::successful_stdout;
use sottomano_compositor_model::program_launches::ProgramLaunch;
use tokio::process::Command;

use crate::sink_write_errors::GuestPowerError;

const WAYDROID_PROGRAM: &str = "waydroid";

#[must_use]
pub fn waydroid_session_launch() -> ProgramLaunch {
    ProgramLaunch::new(WAYDROID_PROGRAM, ["session", "start"].map(String::from))
}

pub async fn stop_waydroid_session() -> Result<(), GuestPowerError> {
    successful_stdout(
        WAYDROID_PROGRAM,
        Command::new(WAYDROID_PROGRAM)
            .args(["session", "stop"])
            .output()
            .await,
    )?;
    Ok(())
}
