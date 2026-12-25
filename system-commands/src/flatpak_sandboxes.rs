use sottomano_app_integration::finished_commands::successful_stdout;
use tokio::process::Command;

use crate::sink_write_errors::GuestPowerError;

pub async fn stop_flatpak_instance(instance_id: &str) -> Result<(), GuestPowerError> {
    successful_stdout(
        "flatpak",
        Command::new("flatpak")
            .args(["kill", instance_id])
            .output()
            .await,
    )?;
    Ok(())
}
