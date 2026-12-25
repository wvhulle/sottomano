use std::path::Path;

use sottomano_app_integration::finished_commands::successful_stdout;
use tokio::process::Command;

use crate::sink_write_errors::GuestPowerError;

pub async fn stop_vmware_machine(configuration_file: &Path) -> Result<(), GuestPowerError> {
    successful_stdout(
        "vmrun",
        Command::new("vmrun")
            .arg("stop")
            .arg(configuration_file)
            .arg("soft")
            .output()
            .await,
    )?;
    Ok(())
}
