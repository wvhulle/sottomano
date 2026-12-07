use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::Section,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    network_connectivity::{
        ethernet_connection::{EthernetDetails, Port, PortState},
        icmp_gateway_latency::GatewayLatencies,
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use super::{
    port_address::PortAddress,
    port_connection::{PortConnection, PortConnectionMessage},
    port_dns::PortDns,
    port_link::{LINK_NAME, PortLink, PortMarking},
};
use crate::{
    group_indicators::{
        node_tree::{
            BusLink, GroupState, IndicatorState, Liveness, NodeAction, NodeCard, NodeFeed,
            NodePlace, NodeStateMessage, PanelItem, PanelNode, PinState, Presence,
        },
        subscribed_snapshot::SubscribedSnapshot,
    },
    top_start_zone::network_menu::{
        discovery_freshness::DiscoveryFreshness,
        interface_address_sections::{AddressFamily, InterfaceDnsIndicator},
    },
};

pub struct EthernetPortReadings {
    pub port: PortState,
    pub marking: PortMarking,
    pub freshness: DiscoveryFreshness,
    pub details: SubscribedSnapshot<EthernetDetails>,
    pub gateway_latencies: SubscribedSnapshot<GatewayLatencies>,
}

impl EthernetPortReadings {
    pub fn port_detail_sections(
        &self,
        describe_port: impl Fn(&Port) -> Vec<Section>,
    ) -> Vec<Section> {
        self.details.sections_described_by(|details| {
            details
                .ports
                .iter()
                .find(|port| port.name == self.port.name)
                .map(&describe_port)
                .unwrap_or_default()
        })
    }
}

#[derive(Clone, Copy)]
pub struct EthernetRowInput<'input> {
    pub readings: &'input EthernetPortReadings,
    pub place: NodePlace,
}

pub struct EthernetPortGroup {
    pub name: NodeName,
    pub readings: EthernetPortReadings,
    pub link: PortLink,
    pub connection: PortConnection,
    pub ipv4_address: PortAddress,
    pub ipv6_address: PortAddress,
    pub dns: PortDns,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum EthernetPortMessage {
    Details(SnapshotDelivery<EthernetDetails>),
    GatewayLatencies(SnapshotDelivery<GatewayLatencies>),
    Link(NodeStateMessage),
    Connection(PortConnectionMessage),
    Ipv4Address(NodeStateMessage),
    Ipv6Address(NodeStateMessage),
    Dns(NodeStateMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for EthernetPortMessage {
    fn from(message: NodeStateMessage) -> Self {
        EthernetPortMessage::State(message)
    }
}

impl EthernetPortGroup {
    #[must_use]
    pub fn new(
        name: NodeName,
        port: PortState,
        marking: PortMarking,
        freshness: DiscoveryFreshness,
        system_bus: BusLink<SystemBus>,
    ) -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::durable(
            IndicatorGroupFamily::EthernetPorts,
            port.name.clone(),
        ));
        let row_state = |name| IndicatorState::from(state.row_key(NodeName::fixed(name)));
        Self {
            system_bus,
            name,
            readings: EthernetPortReadings {
                port,
                marking,
                freshness,
                details: SubscribedSnapshot::default(),
                gateway_latencies: SubscribedSnapshot::default(),
            },
            link: PortLink {
                state: row_state(LINK_NAME),
            },
            connection: PortConnection {
                state: row_state(PortConnection::NAME),
            },
            ipv4_address: PortAddress {
                family: AddressFamily::Ipv4,
                state: row_state(AddressFamily::Ipv4.title()),
            },
            ipv6_address: PortAddress {
                family: AddressFamily::Ipv6,
                state: row_state(AddressFamily::Ipv6.title()),
            },
            dns: PortDns {
                state: row_state(InterfaceDnsIndicator::NAME),
            },
            state,
        }
    }

    fn row_input(&self, place: NodePlace) -> EthernetRowInput<'_> {
        EthernetRowInput {
            readings: &self.readings,
            place,
        }
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, EthernetPortMessage> {
        IconGlyph::from(Phosphor::ShareNetwork(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, EthernetPortMessage> {
        self.link
            .view(config, clock, self.row_input(place))
            .map(EthernetPortMessage::Link)
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
        shown: impl Fn(&IndicatorState) -> bool,
        placed: impl Fn(&IndicatorState, Element<'node, EthernetPortMessage>) -> Placed,
    ) -> Vec<Placed> {
        let readings = &self.readings;
        let input = self.row_input(place);
        let link_row = (shown(&self.link.state)).then(|| {
            placed(
                &self.link.state,
                self.link
                    .view(config, clock, input)
                    .map(EthernetPortMessage::Link),
            )
        });
        let connection_row = (shown(&self.connection.state)).then(|| {
            placed(
                &self.connection.state,
                self.connection
                    .view(config, clock, input)
                    .map(EthernetPortMessage::Connection),
            )
        });
        let address_rows = [&self.ipv4_address, &self.ipv6_address]
            .into_iter()
            .filter(|address| {
                address.presence(readings) == Presence::Listed && shown(&address.state)
            })
            .map(|address| match address.family {
                AddressFamily::Ipv4 => placed(
                    &address.state,
                    address
                        .view(config, clock, input)
                        .map(EthernetPortMessage::Ipv4Address),
                ),
                AddressFamily::Ipv6 => placed(
                    &address.state,
                    address
                        .view(config, clock, input)
                        .map(EthernetPortMessage::Ipv6Address),
                ),
            });
        let dns_row = (self.dns.presence(readings) == Presence::Listed && shown(&self.dns.state))
            .then(|| {
                placed(
                    &self.dns.state,
                    self.dns
                        .view(config, clock, input)
                        .map(EthernetPortMessage::Dns),
                )
            });
        link_row
            .into_iter()
            .chain(connection_row)
            .chain(address_rows)
            .chain(dns_row)
            .collect()
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, EthernetPortMessage>> {
        self.placed_rows(
            config,
            clock,
            NodePlace::MenuRow(layout),
            |_| true,
            IndicatorState::menu_item,
        )
    }

    #[must_use]
    pub fn card(&self, config: &Config, row: &NodeName) -> NodeCard {
        let headline_name = self.link.name();
        let row = self.state.headline_row(row, &headline_name);
        let readings = &self.readings;
        let input = self.row_input(NodePlace::PanelItem);
        match row {
            name if *name == self.link.name() => NodeCard::described(
                self.link.sections(readings),
                &self.link.gestures(config, input),
            ),
            name if *name == self.connection.name() => NodeCard::described(
                self.connection.sections(readings),
                &self.connection.gestures(config, input),
            ),
            name if *name == self.ipv4_address.name() => NodeCard::described(
                self.ipv4_address.sections(readings),
                &self.ipv4_address.gestures(config, input),
            ),
            name if *name == self.ipv6_address.name() => NodeCard::described(
                self.ipv6_address.sections(readings),
                &self.ipv6_address.gestures(config, input),
            ),
            name if *name == self.dns.name() => NodeCard::described(
                self.dns.sections(readings),
                &self.dns.gestures(config, input),
            ),
            _ => NodeCard {
                sections: Vec::new(),
                press_actions: Vec::new(),
            },
        }
    }

    fn to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<EthernetPortMessage> {
        NodeAction::Batch(vec![
            self.link
                .update(message.clone(), config, clock)
                .map(EthernetPortMessage::Link),
            self.connection
                .update(PortConnectionMessage::State(message.clone()), config, clock)
                .map(EthernetPortMessage::Connection),
            self.ipv4_address
                .update(message.clone(), config, clock)
                .map(EthernetPortMessage::Ipv4Address),
            self.ipv6_address
                .update(message.clone(), config, clock)
                .map(EthernetPortMessage::Ipv6Address),
            self.dns
                .update(message.clone(), config, clock)
                .map(EthernetPortMessage::Dns),
        ])
    }
}

impl PanelNode for EthernetPortGroup {
    type Message = EthernetPortMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, EthernetPortMessage> {
        match place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name.to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(self.headline_view(config, clock, NodePlace::Handle(Default::default())))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(
                            self.link
                                .icon_view(config, &self.readings)
                                .map(EthernetPortMessage::Link),
                        )
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        config,
                        clock,
                        NodePlace::PanelItem,
                        |state| state.effective_pin() == PinState::Pinned,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            NodePlace::Handle(_) => row![
                self.icon_view(config),
                self.headline_view(config, clock, place)
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn update(
        &mut self,
        message: EthernetPortMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<EthernetPortMessage> {
        match message {
            EthernetPortMessage::Details(delivery) => {
                self.readings.details.receive(delivery, clock);
                NodeAction::None
            }
            EthernetPortMessage::GatewayLatencies(delivery) => {
                self.readings.gateway_latencies.receive(delivery, clock);
                NodeAction::None
            }
            EthernetPortMessage::Link(message) => self
                .link
                .update(message, config, clock)
                .map(EthernetPortMessage::Link),
            EthernetPortMessage::Connection(message) => self
                .connection
                .update(message, config, clock)
                .map(EthernetPortMessage::Connection),
            EthernetPortMessage::Ipv4Address(message) => self
                .ipv4_address
                .update(message, config, clock)
                .map(EthernetPortMessage::Ipv4Address),
            EthernetPortMessage::Ipv6Address(message) => self
                .ipv6_address
                .update(message, config, clock)
                .map(EthernetPortMessage::Ipv6Address),
            EthernetPortMessage::Dns(message) => self
                .dns
                .update(message, config, clock)
                .map(EthernetPortMessage::Dns),
            EthernetPortMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                self.system_bus.adopt(&message);

                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![restored, self.to_rows(&message, config, clock)])
            }
            EthernetPortMessage::State(message) => {
                self.system_bus.adopt(&message);

                let changed = self.state.update(message);
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.to_rows(&inherit, config, clock)])
            }
        }
    }

    fn subscription(&self, _config: &Config) -> Subscription<EthernetPortMessage> {
        let card_open = [
            self.link.state.liveness(),
            self.connection.state.liveness(),
            self.ipv4_address.state.liveness(),
            self.ipv6_address.state.liveness(),
            self.dns.state.liveness(),
        ]
        .contains(&Liveness::Open);
        if card_open {
            Subscription::batch([
                NodeFeed::on_bus::<EthernetDetails, _>(
                    &self.system_bus,
                    |bus, ()| bus,
                    EthernetPortMessage::Details,
                )
                .subscription(),
                NodeFeed::on_bus::<GatewayLatencies, _>(
                    &self.system_bus,
                    |bus, ()| bus,
                    EthernetPortMessage::GatewayLatencies,
                )
                .subscription(),
            ])
        } else {
            Subscription::none()
        }
    }
}
