use std::process;

use sottomano_app_integration::finished_commands::{self, successful_stdout};
use sottomano_system_readings::screen_brightness_color::solar_switch_schedule::ColorMode;
use tokio::process::Command;

pub async fn toggle_mode() -> Result<(), finished_commands::Error> {
    successful_stdout("umbra", Command::new("umbra").arg("toggle").output().await).map(drop)
}

pub fn set_mode(mode: ColorMode) -> Result<(), finished_commands::Error> {
    successful_stdout(
        "umbra",
        process::Command::new("umbra")
            .args(["set", mode.umbra_name()])
            .output(),
    )
    .map(drop)
}
