use sottomano_app_integration::finished_commands::{self, successful_stdout};
use sottomano_compositor_model::program_launches::ProgramLaunch;
use sottomano_system_readings::network_connectivity::{
    tailscale_exit_nodes::ExitRoutingSwitch,
    tailscale_status::{ADMIN_CONSOLE_URL, ExitOfferSwitch, TailscaleSwitch},
};
use tokio::process::Command;

pub async fn switch_tailscale(
    tailscale_switch: TailscaleSwitch,
) -> Result<(), finished_commands::Error> {
    let subcommand = match tailscale_switch {
        TailscaleSwitch::Up => "up",
        TailscaleSwitch::Down => "down",
    };
    successful_stdout(
        "tailscale",
        Command::new("tailscale").args([subcommand]).output().await,
    )
    .map(drop)
}

pub async fn switch_exit_offer(
    exit_offer_switch: ExitOfferSwitch,
) -> Result<(), finished_commands::Error> {
    let set_argument = exit_offer_argument(exit_offer_switch);
    successful_stdout(
        "tailscale",
        Command::new("tailscale")
            .args(["set", set_argument])
            .output()
            .await,
    )
    .map(drop)
}

#[must_use]
pub fn admin_console_launch() -> ProgramLaunch {
    ProgramLaunch::new("xdg-open", [ADMIN_CONSOLE_URL.to_owned()])
}

fn exit_offer_argument(exit_offer_switch: ExitOfferSwitch) -> &'static str {
    match exit_offer_switch {
        ExitOfferSwitch::StartOffering => "--advertise-exit-node=true",
        ExitOfferSwitch::StopOffering => "--advertise-exit-node=false",
    }
}

pub async fn switch_exit_routing(
    exit_routing_switch: ExitRoutingSwitch,
) -> Result<(), finished_commands::Error> {
    let set_argument = exit_routing_argument(&exit_routing_switch);
    successful_stdout(
        "tailscale",
        Command::new("tailscale")
            .args(["set", &set_argument])
            .output()
            .await,
    )
    .map(drop)
}

fn exit_routing_argument(exit_routing_switch: &ExitRoutingSwitch) -> String {
    match exit_routing_switch {
        ExitRoutingSwitch::UseExitNode { ip } => format!("--exit-node={ip}"),
        ExitRoutingSwitch::StopUsingExitNode => "--exit-node=".to_owned(),
        ExitRoutingSwitch::AllowLanAccess => "--exit-node-allow-lan-access=true".to_owned(),
        ExitRoutingSwitch::BlockLanAccess => "--exit-node-allow-lan-access=false".to_owned(),
    }
}
