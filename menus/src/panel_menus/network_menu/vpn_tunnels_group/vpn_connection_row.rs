use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::network_connectivity::{
    network_manager_proxies::{AddressAssignment, NmConnectionSwitch},
    network_manager_vpn_connections::{
        ServerBanner, VpnActivity, VpnConnection, VpnRemoteGateway, VpnState,
    },
};
use sottomano_toml_config::severity::Severity;

use super::{VpnTunnelsBusRequest, VpnTunnelsGroup, VpnTunnelsGroupNode, VpnTunnelsInteraction};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
        toggle_control::SwitchPosition,
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

fn vpn_connection_indicator(connection: &VpnConnection) -> GroupIndicator<'_> {
    let state = match &connection.activity {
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
    };
    GroupIndicator::glyph_only(
        connection.name.clone(),
        Phosphor::LockKey(Weight::Regular).into(),
    )
    .with_status_look(state)
    .with_hover_card(Box::new(move |_| vpn_connection_hover_card(connection)))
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

impl VpnTunnelsGroup {
    pub(super) fn vpn_connection_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.vpn_connections()
            .iter()
            .map(move |vpn_connection| self.wired_vpn_connection_indicator(vpn_connection))
            .collect()
    }

    fn wired_vpn_connection_indicator<'view>(
        &'view self,
        vpn_connection: &'view VpnConnection,
    ) -> GroupIndicator<'view> {
        let vpn_switch = vpn_connection.switch();
        vpn_connection_indicator(vpn_connection)
            .on_switch_press(
                match vpn_switch {
                    NmConnectionSwitch::Connect(_) => SwitchPosition::Off,
                    NmConnectionSwitch::Disconnect(_) => SwitchPosition::On,
                },
                match vpn_switch {
                    NmConnectionSwitch::Connect(_) => "connect the VPN",
                    NmConnectionSwitch::Disconnect(_) => "disconnect the VPN",
                },
                VpnTunnelsInteraction::SwitchConnection(vpn_switch),
            )
            .with_hover_card(Box::new(move |_| {
                self.network_manager_vpns
                    .hover_card_with(vpn_connection_hover_card(vpn_connection))
            }))
            .refreshed_by(VpnTunnelsInteraction::OnBuses(
                VpnTunnelsBusRequest::RefreshPluginVpns,
            ))
    }
}

pub struct VpnConnectionRow<'model> {
    pub group: VpnTunnelsGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for VpnConnectionRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
