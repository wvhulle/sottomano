use iced::Task;
use sottomano_panel_nodes::group_indicators::node_tree::NodeStateMessage;
use sottomano_system_commands::network_connectivity::tailscale_cli_switches::{
    open_admin, switch_exit_offer, switch_exit_routing, switch_tailscale,
};
use sottomano_system_readings::{
    blocking_background_work::blocking,
    network_connectivity::{
        tailscale_exit_nodes::ExitRoutingSwitch,
        tailscale_status::{ExitOfferSwitch, TailscaleSwitch},
    },
    system_protocol_clients::shell_command_output,
};

#[derive(Debug, Clone)]
pub enum TailnetPress {
    SwitchTailscale(TailscaleSwitch),
    SwitchExitOffer(ExitOfferSwitch),
    SwitchExitRouting(ExitRoutingSwitch),
    OpenAdminConsole,
}

#[derive(Debug, Clone)]
pub enum TailnetRowMessage {
    Press(TailnetPress),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for TailnetRowMessage {
    fn from(message: NodeStateMessage) -> Self {
        TailnetRowMessage::State(message)
    }
}

fn switched_then_refreshed<Message: Send + 'static>(
    switch_label: String,
    switch_work: impl Future<Output = Result<(), shell_command_output::Error>> + Send + 'static,
    refreshed: fn() -> Task<Message>,
) -> Task<Message> {
    Task::future(switch_work).then(move |switched| {
        if let Err(command_error) = switched {
            tracing::warn!(switch = %switch_label, error = %command_error, "tailscale switch failed");
        }
        refreshed()
    })
}

pub fn pressed_then_refreshed<Message: Send + 'static>(
    press: TailnetPress,
    refreshed: fn() -> Task<Message>,
) -> Task<Message> {
    match press {
        TailnetPress::SwitchTailscale(tailscale_switch) => switched_then_refreshed(
            format!("{tailscale_switch:?}"),
            switch_tailscale(tailscale_switch),
            refreshed,
        ),
        TailnetPress::SwitchExitOffer(exit_offer_switch) => switched_then_refreshed(
            format!("{exit_offer_switch:?}"),
            switch_exit_offer(exit_offer_switch),
            refreshed,
        ),
        TailnetPress::SwitchExitRouting(exit_routing_switch) => switched_then_refreshed(
            format!("{exit_routing_switch:?}"),
            switch_exit_routing(exit_routing_switch),
            refreshed,
        ),
        TailnetPress::OpenAdminConsole => Task::future(blocking("tailscale admin", || {
            if let Err(open_failure) = open_admin() {
                tracing::warn!(error = %open_failure, "could not open the tailscale admin console");
            }
        }))
        .discard(),
    }
}
