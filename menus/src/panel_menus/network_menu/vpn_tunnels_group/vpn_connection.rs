use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::network_connectivity::{
    network_manager_proxies::{AddressAssignment, NmConnectionSwitch},
    network_manager_vpn_connections::{
        ServerBanner, VpnActivity, VpnConnection, VpnRemoteGateway, VpnState,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{VpnTunnelsBusRequest, VpnTunnelsGroup, VpnTunnelsInteraction, VpnTunnelsMessage};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::NodeIcon,
        panel_node::{Held, Indicator, PanelNode, Press, Refresh},
        toggle_control::SwitchPosition,
    },
    panel_menus::network_menu::vpn_tunnels_group::NetworkManagerVpns,
};

fn vpn_connection_state(connection: &VpnConnection) -> StatusLook {
    match &connection.activity {
        VpnActivity::Inactive => StatusLook {
            activity: Activity::Off,
            ..StatusLook::default()
        },
        VpnActivity::Active(tunnel) => match tunnel.vpn_state {
            VpnState::Activated => StatusLook::default(),
            VpnState::Failed => StatusLook {
                severity: Severity::Warning,
                ..StatusLook::default()
            },
            VpnState::Disconnected => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
            VpnState::Preparing
            | VpnState::NeedsAuthentication
            | VpnState::Connecting
            | VpnState::AwaitingAddress => StatusLook {
                activity: Activity::Pending,
                ..StatusLook::default()
            },
        },
    }
}

fn vpn_connection_hover_card(connection: &VpnConnection) -> Vec<Section> {
    let mut connection_entries = vec![LabeledValue::new(
        connection.name.as_str(),
        connection.protocol_label(),
    )];
    if let VpnRemoteGateway::Configured(gateway) = &connection.remote_gateway {
        connection_entries.push(LabeledValue::new("Gateway", gateway.as_str()));
    }
    let VpnActivity::Active(tunnel) = &connection.activity else {
        connection_entries.push(LabeledValue::new("State", "not connected"));
        return vec![Section::new(
            "Connection",
            dictionary_table(connection_entries),
        )];
    };
    let state_entry = LabeledValue::new("State", tunnel.vpn_state.label());
    connection_entries.push(match tunnel.vpn_state {
        VpnState::Failed => state_entry.level(Severity::Warning),
        _ => state_entry,
    });
    if let AddressAssignment::Assigned(block) = &tunnel.ipv4 {
        connection_entries.push(LabeledValue::new("IPv4", block.address.as_str()));
    }
    if let AddressAssignment::Assigned(block) = &tunnel.ipv6 {
        connection_entries.push(LabeledValue::new("IPv6", block.address.as_str()));
    }
    connection_entries.extend(
        tunnel
            .dns
            .iter()
            .map(|nameserver| LabeledValue::new("DNS", nameserver.as_str())),
    );
    let banner_entries = match &tunnel.banner {
        ServerBanner::Message(banner) => vec![LabeledValue::new("Banner", banner.as_str())],
        ServerBanner::Silent => Vec::new(),
    };
    vec![
        Section::new("Connection", dictionary_table(connection_entries)),
        Section::new("Banner", dictionary_table(banner_entries)),
    ]
}

pub struct VpnConnectionNode<'model> {
    pub vpn_tunnels: &'model VpnTunnelsGroup,
    pub connection: &'model VpnConnection,
}

impl<'model> PanelNode<'model> for VpnConnectionNode<'model> {
    type Message = VpnTunnelsMessage;
    type Interaction = VpnTunnelsInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(self.connection.name.clone().into())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::LockKey(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.vpn_tunnels
            .network_manager_vpns
            .hover_card_with(vpn_connection_hover_card(self.connection))
    }
}

impl<'model> Indicator<'model> for VpnConnectionNode<'model> {
    type Reading = NetworkManagerVpns;

    fn reading(&self) -> Held<'model, NetworkManagerVpns> {
        Held::from(&self.vpn_tunnels.network_manager_vpns)
    }

    fn alert(
        &self,
        _vpns: &'model NetworkManagerVpns,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(
            self.connection.name.clone(),
            vpn_connection_state(self.connection),
        )
    }

    fn pressed(
        &self,
        _vpns: &'model NetworkManagerVpns,
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, VpnTunnelsInteraction> {
        let vpn_switch = self.connection.switch();
        match gesture {
            MouseGesture::LeftClick => Press::Switches {
                position: match vpn_switch {
                    NmConnectionSwitch::Connect(_) => SwitchPosition::Off,
                    NmConnectionSwitch::Disconnect(_) => SwitchPosition::On,
                },
                does: match vpn_switch {
                    NmConnectionSwitch::Connect(_) => "connect the VPN",
                    NmConnectionSwitch::Disconnect(_) => "disconnect the VPN",
                },
                interaction: VpnTunnelsInteraction::SwitchConnection(vpn_switch),
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<VpnTunnelsMessage, VpnTunnelsInteraction> {
        Refresh::Interaction(VpnTunnelsInteraction::OnBuses(
            VpnTunnelsBusRequest::RefreshPluginVpns,
        ))
    }
}
