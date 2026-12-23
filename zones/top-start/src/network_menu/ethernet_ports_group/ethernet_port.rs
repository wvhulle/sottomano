use std::sync::Arc;

use corredo::{
    engagement::Engagement,
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
    NodeStateMessage, PanelItem, PanelNode, PinState, Presence,
};
use sottomano_surfaces::{
    background_runtime::{background_work::pushed_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    Source,
    network_connectivity::{
        ethernet_connection::{
            EthernetDetails, EthernetDetailsSource, EthernetSource, Port, PortState,
        },
        icmp_gateway_latency::{GatewayLatenciesSource, RoutedGatewaysSource},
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
use crate::network_menu::interface_address_sections::{
    AddressFamily, GatewayReadings, InterfaceDnsIndicator,
};

#[derive(Clone, Copy)]
pub struct EthernetPortRowFromParent<'parent> {
    pub port: &'parent PortState,
    pub marking: &'parent PortMarking,
    pub discovery: &'parent LatestSourceValue<EthernetSource>,
    pub details: &'parent LatestSourceValue<EthernetDetailsSource>,
    pub gateway_latencies: &'parent LatestSourceValue<GatewayLatenciesSource>,
    pub routed_gateways: &'parent LatestSourceValue<RoutedGatewaysSource>,
}

impl EthernetPortRowFromParent<'_> {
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
    pub port: PortState,
    pub marking: PortMarking,
    pub details: LatestSourceValue<EthernetDetailsSource>,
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
    Details(Result<Arc<EthernetDetails>, <EthernetDetailsSource as Source>::SourceError>),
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
    pub fn row_livenesses(&self) -> [Liveness; 5] {
        [
            self.link.state.liveness(&self.state),
            self.connection.state.liveness(&self.state),
            self.ipv4_address.state.liveness(&self.state),
            self.ipv6_address.state.liveness(&self.state),
            self.dns.state.liveness(&self.state),
        ]
    }

    pub(super) fn row_input<'node>(
        &'node self,
        readings: EthernetPortReadings<'node>,
    ) -> EthernetPortRowFromParent<'node> {
        EthernetPortRowFromParent {
            port: &self.port,
            marking: &self.marking,
            discovery: readings.discovery,
            details: &self.details,
            gateway_latencies: readings.gateways.gateway_latencies,
            routed_gateways: readings.gateways.routed_gateways,
        }
    }

    #[must_use]
    pub fn new(
        name: NodeName,
        port: PortState,
        marking: PortMarking,
        system_bus: &BusLink<SystemBus>,
    ) -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::durable(
            IndicatorGroupFamily::EthernetPorts,
            port.name.clone(),
        ));
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        Self {
            system_bus: system_bus.clone(),
            name,
            port,
            marking,
            details: LatestSourceValue::default(),
            link: PortLink {
                state: row_state(LINK_NAME),
            },
            connection: PortConnection {
                system_bus: system_bus.clone(),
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

    fn headline_view<'node>(
        &'node self,
        readings: EthernetPortReadings<'node>,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
    ) -> Element<'node, EthernetPortMessage> {
        self.link
            .view(config, clock, place, self.row_input(readings), &self.state)
            .map(EthernetPortMessage::Link)
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        readings: EthernetPortReadings<'node>,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        shown: impl Fn(&IndicatorState) -> bool,
        placed: impl Fn(&IndicatorState, Element<'node, EthernetPortMessage>) -> Placed,
    ) -> Vec<Placed> {
        let row_input = self.row_input(readings);
        let input = self.row_input(readings);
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
                PortAddress::presence(row_input) == Presence::Listed && shown(&address.state)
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
        let dns_row = (self.presence_of_dns(readings) == Presence::Listed
            && shown(&self.dns.state))
        .then(|| {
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
        readings: EthernetPortReadings<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, EthernetPortMessage>> {
        self.placed_rows(
            readings,
            config,
            clock,
            DrawPlacement::MenuRow(layout),
            |_| true,
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    #[must_use]
    pub fn card(
        &self,
        readings: EthernetPortReadings<'_>,
        config: &Config,
        row: &NodeName,
        clock: Clock,
    ) -> Option<HoverCard> {
        let headline_name = self.link.name();
        let row = self.state.headline_row(row, &headline_name);
        let input = self.row_input(readings);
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

    #[must_use]
    pub fn presence_of_dns(&self, readings: EthernetPortReadings<'_>) -> Presence {
        let row_input = self.row_input(readings);
        match row_input.port.link_state {
            LinkPhase::Up => Presence::Listed,
            LinkPhase::Switching | LinkPhase::Down => Presence::Unlisted,
        }
    }
}

#[derive(Clone, Copy)]
pub struct EthernetPortReadings<'parent> {
    pub discovery: &'parent LatestSourceValue<EthernetSource>,
    pub gateways: GatewayReadings<'parent>,
}

impl PanelNode for EthernetPortGroup {
    type Message = EthernetPortMessage;
    type FromParent<'parent> = EthernetPortReadings<'parent>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        readings: Self::FromParent<'node>,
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
                        readings,
                        config,
                        clock,
                        DrawPlacement::Handle(Engagement::default()),
                    ))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(
                            PortLink::icon_view(config, self.row_input(readings))
                                .map(EthernetPortMessage::Link),
                        )
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        readings,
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
                self.headline_view(readings, config, clock, placement)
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
                self.details.receive_pushed(delivery);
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
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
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
        let card_open = self.row_livenesses().contains(&Liveness::Open);
        if card_open {
            Subscription::batch([self
                .system_bus
                .subscription(|system_bus| {
                    pushed_subscription(EthernetDetailsSource { system_bus })
                })
                .map(EthernetPortMessage::Details)])
        } else {
            Subscription::none()
        }
    }
}
