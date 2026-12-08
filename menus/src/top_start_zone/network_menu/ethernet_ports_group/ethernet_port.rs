use corredo::{
    engagement::Engagement,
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
    hover_cards::hover_card_body::{
        Caption, Section, SectionBody, SectionContent, hover_card_source_delivery::HoverCard,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    SnapshotFetch,
    network_connectivity::{
        ethernet_connection::{EthernetDetails, Port, PortState},
        icmp_gateway_latency::GatewayLatencies,
        network_manager_proxies::LinkPhase,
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
            BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
            NodeStateMessage, PanelItem, PanelNode, PinState, Presence,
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
    pub fn port_detail_section(&self, describe_port: impl Fn(&Port) -> SectionBody) -> Section {
        self.details.section(|details| {
            details
                .ports
                .iter()
                .find(|port| port.name == self.port.name)
                .map_or_else(
                    || SectionBody {
                        caption: Caption::Uncaptioned,
                        content: SectionContent::Paragraph("the port is no longer listed".into()),
                    },
                    &describe_port,
                )
        })
    }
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
    Details(SnapshotFetch<EthernetDetails>),
    GatewayLatencies(SnapshotFetch<GatewayLatencies>),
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

    fn row_input(&self) -> &'_ EthernetPortReadings {
        &self.readings
    }

    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
    ) -> Element<'node, EthernetPortMessage> {
        self.link
            .view(config, clock, place, self.row_input(), &self.state)
            .map(EthernetPortMessage::Link)
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        shown: impl Fn(&IndicatorState) -> bool,
        placed: impl Fn(&IndicatorState, Element<'node, EthernetPortMessage>) -> Placed,
    ) -> Vec<Placed> {
        let readings = &self.readings;
        let input = self.row_input();
        let link_row = (shown(&self.link.state)).then(|| {
            placed(
                &self.link.state,
                self.link
                    .view(config, clock, place, input, &self.state)
                    .map(EthernetPortMessage::Link),
            )
        });
        let connection_row = (shown(&self.connection.state)).then(|| {
            placed(
                &self.connection.state,
                self.connection
                    .view(config, clock, place, input, &self.state)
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
                        .view(config, clock, place, input, &self.state)
                        .map(EthernetPortMessage::Ipv4Address),
                ),
                AddressFamily::Ipv6 => placed(
                    &address.state,
                    address
                        .view(config, clock, place, input, &self.state)
                        .map(EthernetPortMessage::Ipv6Address),
                ),
            });
        let dns_row =
            (self.presence_of_dns() == Presence::Listed && shown(&self.dns.state)).then(|| {
                placed(
                    &self.dns.state,
                    self.dns
                        .view(config, clock, place, input, &self.state)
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

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, EthernetPortMessage>> {
        self.placed_rows(
            config,
            clock,
            DrawPlacement::MenuRow(layout),
            |_| true,
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    #[must_use]
    pub fn card(&self, config: &Config, row: &NodeName, clock: Clock) -> Option<HoverCard> {
        let headline_name = self.link.name();
        let row = self.state.headline_row(row, &headline_name);
        let input = self.row_input();
        match row {
            name if *name == self.link.name() => {
                Some(self.link.hover_card(config, clock, input, &self.state))
            }
            name if *name == self.connection.name() => {
                Some(
                    self.connection
                        .hover_card(config, clock, input, &self.state),
                )
            }
            name if *name == self.ipv4_address.name() => {
                Some(
                    self.ipv4_address
                        .hover_card(config, clock, input, &self.state),
                )
            }
            name if *name == self.ipv6_address.name() => {
                Some(
                    self.ipv6_address
                        .hover_card(config, clock, input, &self.state),
                )
            }
            name if *name == self.dns.name() => {
                Some(self.dns.hover_card(config, clock, input, &self.state))
            }
            _ => None,
        }
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<EthernetPortMessage> {
        NodeAction::Batch(vec![
            self.link
                .update(message.clone(), config, clock, &self.state)
                .map(EthernetPortMessage::Link),
            self.connection
                .update(
                    PortConnectionMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(EthernetPortMessage::Connection),
            self.ipv4_address
                .update(message.clone(), config, clock, &self.state)
                .map(EthernetPortMessage::Ipv4Address),
            self.ipv6_address
                .update(message.clone(), config, clock, &self.state)
                .map(EthernetPortMessage::Ipv6Address),
            self.dns
                .update(message.clone(), config, clock, &self.state)
                .map(EthernetPortMessage::Dns),
        ])
    }

    pub(crate) fn presence_of_dns(&self) -> Presence {
        let readings = &self.readings;
        match readings.port.link_state {
            LinkPhase::Up => Presence::Listed,
            LinkPhase::Switching | LinkPhase::Down => Presence::Unlisted,
        }
    }
}

impl PanelNode for EthernetPortGroup {
    type Message = EthernetPortMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, EthernetPortMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, EthernetPortMessage> {
            IconGlyph::from(Phosphor::ShareNetwork(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name.to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.headline_view(
                        config,
                        clock,
                        DrawPlacement::Handle(Engagement::default()),
                    ))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(
                            PortLink::icon_view(config, &self.readings)
                                .map(EthernetPortMessage::Link),
                        )
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        config,
                        clock,
                        DrawPlacement::PanelItem,
                        |state| state.effective_pin(&self.state) == PinState::Pinned,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::Handle(_) => row![
                icon_view(config),
                self.headline_view(config, clock, placement)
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
        _parent_state: Self::ParentState<'_>,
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
                .update(message, config, clock, &self.state)
                .map(EthernetPortMessage::Link),
            EthernetPortMessage::Connection(message) => self
                .connection
                .update(message, config, clock, &self.state)
                .map(EthernetPortMessage::Connection),
            EthernetPortMessage::Ipv4Address(message) => self
                .ipv4_address
                .update(message, config, clock, &self.state)
                .map(EthernetPortMessage::Ipv4Address),
            EthernetPortMessage::Ipv6Address(message) => self
                .ipv6_address
                .update(message, config, clock, &self.state)
                .map(EthernetPortMessage::Ipv6Address),
            EthernetPortMessage::Dns(message) => self
                .dns
                .update(message, config, clock, &self.state)
                .map(EthernetPortMessage::Dns),
            EthernetPortMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                self.system_bus.adopt(&message);

                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            EthernetPortMessage::State(message) => {
                self.system_bus.adopt(&message);

                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<EthernetPortMessage> {
        let card_open = [
            self.link.state.liveness(&self.state),
            self.connection.state.liveness(&self.state),
            self.ipv4_address.state.liveness(&self.state),
            self.ipv6_address.state.liveness(&self.state),
            self.dns.state.liveness(&self.state),
        ]
        .contains(&Liveness::Open);
        if card_open {
            Subscription::batch([
                self.system_bus
                    .snapshot_subscription::<EthernetDetails>(|bus| bus)
                    .map(EthernetPortMessage::Details),
                self.system_bus
                    .snapshot_subscription::<GatewayLatencies>(|bus| bus)
                    .map(EthernetPortMessage::GatewayLatencies),
            ])
        } else {
            Subscription::none()
        }
    }
}
