use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Alignment, Element, widget::row};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState,
        NodeAction, NodeGesture, NodeGestures, NodeStateMessage, NodeValue, PanelItem, PanelNode,
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_commands::network_connectivity::network_manager_activations::switch_nm_connection;
use sottomano_system_readings::{
    network_connectivity::{
        network_manager_proxies::{AddressAssignment, NmConnectionSwitch},
        network_manager_vpn_connections::{
            NetworkManagerVpnsSource, ServerBanner, VpnActivity, VpnConnection, VpnRemoteGateway,
            VpnState,
        },
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::{Config, severity::Severity};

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
    pub system_bus: BusLink<SystemBus>,
    pub connection: VpnConnection,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum VpnConnectionMessage {
    Switch(NmConnectionSwitch),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for VpnConnectionMessage {
    fn from(message: NodeStateMessage) -> Self {
        VpnConnectionMessage::State(message)
    }
}

impl VpnConnectionRow {
    #[must_use]
    pub fn row_name(connection: &VpnConnection) -> NodeName {
        NodeName::Named(connection.name.clone().into())
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, VpnConnectionMessage> {
        status_glyph(
            Phosphor::LockKey(Weight::Regular).into(),
            vpn_connection_state(&self.connection),
            config.theme.font.icon_size_px,
        )
    }
}

impl PanelNode for VpnConnectionRow {
    type Message = VpnConnectionMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<NetworkManagerVpnsSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, VpnConnectionMessage> {
        let vpn_switch = self.connection.switch();
        NodeGestures {
            gestures: vec![match vpn_switch {
                NmConnectionSwitch::Connect(_) => NodeGesture {
                    gesture: MouseGesture::LeftClick,
                    does: "connect the VPN".into(),
                    response: GestureResponse::Switches {
                        position: SwitchPosition::Off,
                        message: VpnConnectionMessage::Switch(vpn_switch),
                    },
                },
                NmConnectionSwitch::Disconnect(_) => NodeGesture {
                    gesture: MouseGesture::LeftClick,
                    does: "disconnect the VPN".into(),
                    response: GestureResponse::Switches {
                        position: SwitchPosition::On,
                        message: VpnConnectionMessage::Switch(vpn_switch),
                    },
                },
            }],
        }
    }

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, VpnConnectionMessage> {
        fn value_view<'node>(
            config: &'node Config,
            network_manager_vpns: &'node LatestSourceValue<NetworkManagerVpnsSource>,
            gestures: &NodeGestures<'node, VpnConnectionMessage>,
        ) -> Element<'node, VpnConnectionMessage> {
            NodeValue::from(network_manager_vpns)
                .view(config, |_| gestures.power_glyph().view(config))
        }

        let gestures = self.gestures(config, from_parent);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => gestures
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config))
                        .value(value_view(config, from_parent, &gestures))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                row![
                    self.icon_view(config),
                    value_view(config, from_parent, &gestures)
                ]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
            )
            .pressed_by(gestures)
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent, &gestures),
        }
    }

    fn update(
        &mut self,
        message: VpnConnectionMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<VpnConnectionMessage> {
        match message {
            VpnConnectionMessage::Switch(connection_switch) => {
                let BusLink::Connected(system_bus) = &self.system_bus else {
                    return NodeAction::None;
                };
                logged_failure_task(
                    format!("NetworkManager VPN {connection_switch:?}"),
                    switch_nm_connection(system_bus.clone(), connection_switch),
                )
                .into()
            }
            VpnConnectionMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }
}

impl CardedNode for VpnConnectionRow {
    fn name(&self) -> NodeName {
        Self::row_name(&self.connection)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let network_manager_vpns = from_parent;
        let sections = [network_manager_vpns.section(|_| vpn_connection_section(&self.connection))];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
