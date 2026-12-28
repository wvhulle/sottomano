use sottomano_app_integration::finished_commands::{self, successful_stdout};
use tokio::process::Command;

pub async fn applied_package_json(
    installable: &str,
    applied_function: &str,
) -> Result<String, finished_commands::Error> {
    successful_stdout(
        "nix",
        Command::new("nix")
            .args([
                "eval",
                "--impure",
                "--json",
                installable,
                "--apply",
                applied_function,
            ])
            .envs([
                ("NIXPKGS_ALLOW_UNFREE", "1"),
                ("NIXPKGS_ALLOW_INSECURE", "1"),
                ("NIXPKGS_ALLOW_BROKEN", "1"),
            ])
            .output()
            .await,
    )
}
