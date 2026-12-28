use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
    IndicatorNode, KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeStateMessage,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, Section, SectionBody, SectionContent},
        latest_source_value::LatestSourceValue,
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::ethernet_port_indicators::EthernetPortIndicatorKey,
};
use sottomano_system_readings::{
    Source,
    network_connectivity::ethernet_connection::{
        EthernetDetails, EthernetDetailsSource, EthernetSource, Port, PortState,
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use super::{
    port_address::PortAddress,
    port_connection::PortConnection,
    port_dns::PortDns,
    port_link::{PortLink, PortMarking},
};
use crate::network_menu::interface_address_sections::{AddressFamily, GatewayReadings};

#[derive(Clone, Copy)]
pub struct EthernetPortInput<'parent> {
    pub port: &'parent PortState,
    pub marking: PortMarking,
    pub discovery: &'parent LatestSourceValue<EthernetSource>,
    pub details: &'parent LatestSourceValue<EthernetDetailsSource>,
    pub gateways: GatewayReadings<'parent>,
    pub system_bus: &'parent BusLink<SystemBus>,
}

impl EthernetPortInput<'_> {
    pub fn port_detail_section(&self, describe_port: impl Fn(&Port) -> SectionBody) -> Section {
        self.details.section(|details| {
            details
                .ports
                .iter()
                .find(|listed| listed.name == self.port.name)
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

#[derive(Clone, Copy)]
pub struct EthernetPortReadings<'parent> {
    pub discovery: &'parent LatestSourceValue<EthernetSource>,
    pub gateways: GatewayReadings<'parent>,
}

#[derive(Debug, Clone, Copy)]
pub enum EthernetIndicatorMessage {
    ConnectionToggled,
}

pub struct EthernetPortGroup {
    pub name: NodeName,
    pub port: PortState,
    pub marking: PortMarking,
    pub details: LatestSourceValue<EthernetDetailsSource>,
    pub indicators: ChildNodes<EthernetPortGroup>,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum EthernetPortMessage {
    Details(Result<EthernetDetails, <EthernetDetailsSource as Source>::SourceError>),
    Indicator(KeyedChildEvent<EthernetPortIndicatorKey, EthernetIndicatorMessage>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<EthernetPortIndicatorKey, EthernetIndicatorMessage>>
    for EthernetPortMessage
{
    fn from(event: KeyedChildEvent<EthernetPortIndicatorKey, EthernetIndicatorMessage>) -> Self {
        EthernetPortMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for EthernetPortMessage {
    fn from(message: NodeStateMessage) -> Self {
        EthernetPortMessage::State(message)
    }
}

impl Index<EthernetPortIndicatorKey> for EthernetPortGroup {
    type Output = dyn IndicatorNode<EthernetPortGroup>;

    fn index(&self, key: EthernetPortIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for EthernetPortGroup {
    type ChildKey = EthernetPortIndicatorKey;
    type Child = dyn IndicatorNode<EthernetPortGroup>;
    type ChildMessage = EthernetIndicatorMessage;
    type ChildInput<'parent> = EthernetPortInput<'parent>;
    type Message = EthernetPortMessage;

    fn child_keys(&self) -> impl Iterator<Item = EthernetPortIndicatorKey> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for EthernetPortGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.name.to_string())
    }
}

impl EthernetPortGroup {
    #[must_use]
    pub fn new(
        name: NodeName,
        port: PortState,
        marking: PortMarking,
        system_bus: &BusLink<SystemBus>,
    ) -> Self {
        let state = GroupState::from(IndicatorGroupKey::durable(
            IndicatorGroupFamily::EthernetPorts,
            port.name.clone(),
        ));
        Self {
            name,
            port,
            marking,
            details: LatestSourceValue::default(),
            indicators: ChildNodes::default()
                .quiet(&state, EthernetPortIndicatorKey::Link, PortLink::default())
                .quiet(
                    &state,
                    EthernetPortIndicatorKey::Connection,
                    PortConnection::default(),
                )
                .quiet(
                    &state,
                    EthernetPortIndicatorKey::Ipv4Address,
                    PortAddress::from(AddressFamily::Ipv4),
                )
                .quiet(
                    &state,
                    EthernetPortIndicatorKey::Ipv6Address,
                    PortAddress::from(AddressFamily::Ipv6),
                )
                .quiet(&state, EthernetPortIndicatorKey::Dns, PortDns::default()),
            state,
            system_bus: system_bus.clone(),
        }
    }

    fn input<'parent>(
        &'parent self,
        readings: EthernetPortReadings<'parent>,
    ) -> EthernetPortInput<'parent> {
        EthernetPortInput {
            port: &self.port,
            marking: self.marking,
            discovery: readings.discovery,
            details: &self.details,
            gateways: readings.gateways,
            system_bus: &self.system_bus,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        readings: EthernetPortReadings<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, EthernetPortMessage>> {
        self.indicators
            .menu_rows(self.input(readings), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        readings: EthernetPortReadings<'node>,
    ) -> Element<'node, EthernetPortMessage> {
        let input = self.input(readings);
        let icon = match placement {
            DrawPlacement::PanelItem => {
                self.indicators
                    .icon(EthernetPortIndicatorKey::Link, input, config, clock)
            }
            DrawPlacement::GroupRow(_)
            | DrawPlacement::IndicatorRow(_)
            | DrawPlacement::Handle(_) => IconGlyph::from(Phosphor::ShareNetwork(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color),
        };
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon,
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            input,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    pub fn update(
        &mut self,
        message: EthernetPortMessage,
        readings: EthernetPortReadings<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<EthernetPortMessage> {
        match message {
            EthernetPortMessage::Details(delivery) => {
                self.details.receive(delivery, clock);
                NodeAction::None
            }
            EthernetPortMessage::Indicator(KeyedChildEvent { key, event }) => {
                let input = EthernetPortInput {
                    port: &self.port,
                    marking: self.marking,
                    discovery: readings.discovery,
                    details: &self.details,
                    gateways: readings.gateways,
                    system_bus: &self.system_bus,
                };
                self.indicators
                    .update(key, event, input, &self.state, config, clock)
            }
            EthernetPortMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    #[must_use]
    pub fn details_liveness(&self) -> Liveness {
        self.indicators
            .entries
            .keys()
            .map(|key| self.indicators.liveness(key.clone(), &self.state))
            .find(|liveness| *liveness == Liveness::Open)
            .unwrap_or(Liveness::Closed)
    }

    pub fn subscription(&self) -> Subscription<EthernetPortMessage> {
        match self.details_liveness() {
            Liveness::Open => self
                .system_bus
                .subscription(|system_bus| {
                    source_subscription(EthernetDetailsSource { system_bus })
                })
                .map(EthernetPortMessage::Details),
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }

    #[must_use]
    pub fn card(
        &self,
        readings: EthernetPortReadings<'_>,
        row: &NodeName,
        config: &Config,
        clock: Clock,
    ) -> CardOffer {
        let headline = NodeName::Named(EthernetPortIndicatorKey::Link.to_string().into());
        self.indicators.named_card(
            self.state.headline_row(row, &headline),
            self.input(readings),
            config,
            clock,
        )
    }
}
