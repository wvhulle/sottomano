use sottomano_app_integration::finished_commands::successful_stdout;
use sottomano_system_readings::{container_run_state::RunChange, lxc_containers::DEFAULT_LXC_PATH};
use tokio::process::Command;

use crate::sink_write_errors::GuestPowerError;

pub async fn change_lxc_container(
    container_name: &str,
    run_change: RunChange,
) -> Result<(), GuestPowerError> {
    let lxc_program = match run_change {
        RunChange::Start => "lxc-start",
        RunChange::Stop => "lxc-stop",
    };
    successful_stdout(
        lxc_program,
        Command::new(lxc_program)
            .args(["-P", DEFAULT_LXC_PATH, "-n", container_name])
            .output()
            .await,
    )?;
    Ok(())
}
