use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        BusLink, ChildEvent, ChildState, GestureResponse, IndicatorNode, NodeAction, NodeGestures,
        NodeValue, PowerGlyph, PressStates, SectionNode,
        panel_node::PanelNode,
        press_states::{PressOffer, SwitchPressTexts},
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_commands::network_connectivity::network_manager_activations::switch_nm_connection;
use sottomano_system_readings::{
    Source,
    network_connectivity::{
        network_manager_proxies::AddressAssignment,
        network_manager_vpn_connections::{
            NetworkManagerVpnsSource, ServerBanner, VpnActivity, VpnConnection, VpnRemoteGateway,
            VpnState,
        },
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{VpnIndicatorMessage, VpnTunnelsGroup, VpnTunnelsInput};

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

fn vpn_connection_section(connection: &VpnConnection) -> SectionBody {
    let gateway = match &connection.remote_gateway {
        VpnRemoteGateway::Configured(gateway) => {
            vec![LabeledValue::new("Gateway", gateway.as_str())]
        }
        VpnRemoteGateway::Unconfigured => Vec::new(),
    };
    let protocol = LabeledValue::new(connection.name.as_str(), connection.protocol_label());
    let VpnActivity::Active(tunnel) = &connection.activity else {
        return SectionBody::from(dictionary_table(
            [protocol]
                .into_iter()
                .chain(gateway)
                .chain([LabeledValue::new("State", "not connected")]),
        ));
    };
    let state_entry = LabeledValue::new("State", tunnel.vpn_state.label());
    let state_entry = match tunnel.vpn_state {
        VpnState::Failed => state_entry.level(Severity::Warning),
        _ => state_entry,
    };
    let assigned_address = |label: &'static str, assignment: &AddressAssignment| match assignment {
        AddressAssignment::Assigned(block) => {
            vec![LabeledValue::new(label, block.address.as_str())]
        }
        AddressAssignment::Unassigned => Vec::new(),
    };
    let banner_entries = match &tunnel.banner {
        ServerBanner::Message(banner) => vec![LabeledValue::new("Banner", banner.as_str())],
        ServerBanner::Silent => Vec::new(),
    };
    SectionBody::from(dictionary_table(
        [protocol]
            .into_iter()
            .chain(gateway)
            .chain([state_entry])
            .chain(assigned_address("IPv4", &tunnel.ipv4))
            .chain(assigned_address("IPv6", &tunnel.ipv6))
            .chain(
                tunnel
                    .dns
                    .iter()
                    .map(|nameserver| LabeledValue::new("DNS", nameserver.as_str())),
            )
            .chain(banner_entries),
    ))
}

pub struct VpnConnectionRow {
    pub state: ChildState,
    pub connection: VpnConnection,
    pub sections: BTreeMap<VpnConnectionRowSection, SectionNode<VpnConnectionRow>>,
    pub press_states: PressStates<VpnConnectionRow, SwitchPosition>,
}

impl VpnConnectionRow {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::LockKey(Weight::Regular).into()
    }

    pub(crate) fn listed_sections()
    -> BTreeMap<VpnConnectionRowSection, SectionNode<VpnConnectionRow>> {
        BTreeMap::from([(
            VpnConnectionRowSection::Connection,
            SectionNode::<VpnConnectionRow>::listed(
                NetworkManagerVpnsSource::NAME,
                |node, input, _config, _clock| {
                    input
                        .network_manager_vpns
                        .section(|_| vpn_connection_section(&node.connection))
                },
            ),
        )])
    }

    pub(crate) fn listed_presses() -> PressStates<VpnConnectionRow, SwitchPosition> {
        PressStates::<VpnConnectionRow, SwitchPosition>::switched(
            |node, _input| PressOffer::Offered(SwitchPosition::from(&node.connection.switch())),
            SwitchPressTexts {
                turns_on: "connect the VPN",
                turns_off: "disconnect the VPN",
            },
            |_node, position, _input, _config| GestureResponse::Switches {
                position,
                message: VpnIndicatorMessage::SwitchPressed { position },
            },
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VpnConnectionRowSection {
    Connection,
}

impl From<VpnConnection> for VpnConnectionRow {
    fn from(connection: VpnConnection) -> Self {
        Self {
            state: ChildState::default(),
            connection,
            sections: Self::listed_sections(),
            press_states: Self::listed_presses(),
        }
    }
}

impl Display for VpnConnectionRow {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.connection.name)
    }
}

impl Index<VpnConnectionRowSection> for VpnConnectionRow {
    type Output = SectionNode<VpnConnectionRow>;

    fn index(&self, section: VpnConnectionRowSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for VpnConnectionRow {
    type ChildKey = VpnConnectionRowSection;
    type Child = SectionNode<VpnConnectionRow>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = VpnTunnelsInput<'parent>;
    type Message = VpnIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = VpnConnectionRowSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<VpnTunnelsGroup> for VpnConnectionRow {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn icon<'node>(
        &'node self,
        _input: VpnTunnelsInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, VpnIndicatorMessage> {
        status_glyph(
            self.node_glyph(),
            vpn_connection_state(&self.connection),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: VpnTunnelsInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, VpnIndicatorMessage> {
        ControlledValue::Uncontrolled(
            NodeValue::from(input.network_manager_vpns).view(config, |_| {
                PowerGlyph::Switch(SwitchPosition::from(&self.connection.switch())).view(config)
            }),
        )
    }

    fn update(
        &mut self,
        message: VpnIndicatorMessage,
        input: VpnTunnelsInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<VpnIndicatorMessage>> {
        let (VpnIndicatorMessage::SwitchPressed { .. }, BusLink::Connected(system_bus)) =
            (message, input.system_bus)
        else {
            return NodeAction::None;
        };
        let connection_switch = self.connection.switch();
        logged_failure_task(
            format!("NetworkManager VPN {connection_switch:?}"),
            switch_nm_connection(system_bus.clone(), connection_switch),
        )
        .into()
    }

    fn gestures<'node>(
        &'node self,
        input: VpnTunnelsInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, VpnIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
