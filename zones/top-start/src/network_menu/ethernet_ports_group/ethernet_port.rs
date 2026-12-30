use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
    IndicatorNode, KeyedChildEvent, KeyedGroupMessage, Liveness, NodeAction, NodeGestures,
    NodeStateMessage, group_state_changed, panel_node::PanelNode,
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
    indicator_group_key::NodeName,
    indicator_keys::ethernet_port_indicators::EthernetPortIndicatorKey,
    menu_handles::menu_group_keys::NetworkGroupKey,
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
    PORT_TITLES,
    port_address::PortAddress,
    port_connection::PortConnection,
    port_dns::PortDns,
    port_link::{PortLink, PortMarking, port_marking},
};
use crate::network_menu::{
    NetworkInput, NetworkMenu,
    interface_address_sections::{AddressFamily, GatewayReadings},
    menu_routing::NetworkMenuMessage,
};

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
    pub indicators: BTreeMap<EthernetPortIndicatorKey, Box<dyn IndicatorNode<EthernetPortGroup>>>,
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for EthernetPortGroup {
    type ChildKey = EthernetPortIndicatorKey;
    type Child = dyn IndicatorNode<EthernetPortGroup>;
    type ChildMessage = EthernetIndicatorMessage;
    type ChildInput<'parent> = EthernetPortInput<'parent>;
    type Message = EthernetPortMessage;

    fn child_keys(&self) -> impl Iterator<Item = EthernetPortIndicatorKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for EthernetPortGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.name.to_string())
    }
}

impl EthernetPortGroup {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::ShareNetwork(Weight::Regular).into()
    }

    pub(crate) fn listed_indicators()
    -> BTreeMap<EthernetPortIndicatorKey, Box<dyn IndicatorNode<EthernetPortGroup>>> {
        let indicators: [(
            EthernetPortIndicatorKey,
            Box<dyn IndicatorNode<EthernetPortGroup>>,
        ); 5] = [
            (
                EthernetPortIndicatorKey::Link,
                Box::new(PortLink::default()),
            ),
            (
                EthernetPortIndicatorKey::Connection,
                Box::new(PortConnection::default()),
            ),
            (
                EthernetPortIndicatorKey::Ipv4Address,
                Box::new(PortAddress::from(AddressFamily::Ipv4)),
            ),
            (
                EthernetPortIndicatorKey::Ipv6Address,
                Box::new(PortAddress::from(AddressFamily::Ipv6)),
            ),
            (EthernetPortIndicatorKey::Dns, Box::new(PortDns::default())),
        ];
        BTreeMap::from(indicators)
    }

    #[must_use]
    pub fn new(
        name: NodeName,
        port: PortState,
        marking: PortMarking,
        system_bus: &BusLink<SystemBus>,
    ) -> Self {
        let state = GroupState::default();
        Self {
            name,
            port,
            marking,
            details: LatestSourceValue::default(),
            indicators: Self::listed_indicators(),
            state,
            system_bus: system_bus.clone(),
        }
    }

    #[must_use]
    pub fn details_liveness(&self) -> Liveness {
        self.indicators
            .keys()
            .map(|key| self.liveness_among([key.clone()], &self.state))
            .find(|liveness| *liveness == Liveness::Open)
            .unwrap_or(Liveness::Closed)
    }
}

impl GroupNode for EthernetPortGroup {
    type Parent = NetworkMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn parent_reading_changed(
        &mut self,
        _group_key: &NetworkGroupKey,
        input: NetworkInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<EthernetPortMessage> {
        if let Some(ethernet) = input.readings.ethernet.get() {
            let names = PORT_TITLES.group_titles(ethernet.ports.iter().map(|port| port.attachment));
            if let Some((port, name)) = ethernet
                .ports
                .iter()
                .zip(names)
                .find(|(port, _name)| port.name == self.port.name)
            {
                self.name = name;
                self.port = port.clone();
                self.marking = port_marking(&ethernet.ports, port);
            }
        }
        NodeAction::None
    }

    fn parent_reading_liveness(&self) -> Liveness {
        self.details_liveness()
    }

    fn child_input<'node>(&'node self, input: NetworkInput<'node>) -> EthernetPortInput<'node> {
        let readings = EthernetPortReadings {
            discovery: &input.readings.ethernet,
            gateways: input.readings.gateways(),
        };
        EthernetPortInput {
            port: &self.port,
            marking: self.marking,
            discovery: readings.discovery,
            details: &self.details,
            gateways: readings.gateways,
            system_bus: &self.system_bus,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn headline<'node>(
        &'node self,
        input: NetworkInput<'node>,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        let input = self.child_input(input);
        let icon = match placement {
            DrawPlacement::PanelItem => self[EthernetPortIndicatorKey::Link].headline_icon(
                EthernetPortIndicatorKey::Link,
                input,
                config,
                clock,
            ),
            DrawPlacement::GroupRow(_)
            | DrawPlacement::IndicatorRow(_)
            | DrawPlacement::Handle(_) => self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
        };
        GroupHeadline {
            title: self.to_string(),
            icon,
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn headline_card<'node>(
        &'node self,
        input: NetworkInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        self[EthernetPortIndicatorKey::Link].hover_card(self.child_input(input), config, clock)
    }

    fn update(
        &mut self,
        group_key: &NetworkGroupKey,
        message: EthernetPortMessage,
        input: NetworkInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<EthernetPortMessage> {
        let readings = EthernetPortReadings {
            discovery: &input.readings.ethernet,
            gateways: input.readings.gateways(),
        };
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
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    input,
                    group_key,
                    &self.state,
                    config,
                    clock,
                )
            }
            EthernetPortMessage::State(message) => {
                self.system_bus.adopt(&message);
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: NetworkInput<'_>,
        _config: &Config,
    ) -> Subscription<EthernetPortMessage> {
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
}

impl From<KeyedGroupMessage<NetworkGroupKey, EthernetPortMessage>> for NetworkMenuMessage {
    fn from(keyed: KeyedGroupMessage<NetworkGroupKey, EthernetPortMessage>) -> Self {
        let NetworkGroupKey::EthernetPort(port_name) = keyed.key else {
            unreachable!("only an Ethernet port sends Ethernet port messages")
        };
        NetworkMenuMessage::EthernetPort(port_name, keyed.message)
    }
}

impl TryFrom<NetworkMenuMessage> for EthernetPortMessage {
    type Error = NetworkMenuMessage;

    fn try_from(message: NetworkMenuMessage) -> Result<Self, NetworkMenuMessage> {
        match message {
            NetworkMenuMessage::EthernetPort(_port_name, message) => Ok(message),
            other => Err(other),
        }
    }
}
