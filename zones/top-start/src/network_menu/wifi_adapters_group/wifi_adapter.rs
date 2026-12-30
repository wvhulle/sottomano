use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, DrawPlacement, GroupHeadline, GroupNode, GroupState, IndicatorNode,
    KeyedChildEvent, KeyedGroupMessage, Liveness, NodeAction, NodeGestures, NodeStateMessage,
    group_state_changed, panel_node::PanelNode,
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
    indicator_keys::wifi_adapter_indicators::WifiAdapterIndicatorKey,
    menu_handles::menu_group_keys::NetworkGroupKey,
};
use sottomano_system_readings::{
    Source,
    network_connectivity::{
        network_manager_proxies::RadioPower,
        wifi_connection::{
            WifiAdapter, WifiAdapterDetails, WifiDetails, WifiDetailsSource, WifiSource,
        },
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use super::{
    ADAPTER_TITLES, adapter_address::AdapterAddress, adapter_connection::AdapterConnection,
    adapter_dns::AdapterDns, adapter_signal::AdapterSignal, all_radios::AllWifiRadios,
};
use crate::network_menu::{
    NetworkInput, NetworkMenu,
    interface_address_sections::{AddressFamily, GatewayReadings},
    menu_routing::NetworkMenuMessage,
};

#[derive(Clone, Copy)]
pub struct WifiAdapterInput<'parent> {
    pub adapter: &'parent WifiAdapter,
    pub radio_power: RadioPower,
    pub discovery: &'parent LatestSourceValue<WifiSource>,
    pub details: &'parent LatestSourceValue<WifiDetailsSource>,
    pub gateways: GatewayReadings<'parent>,
    pub system_bus: &'parent BusLink<SystemBus>,
}

impl WifiAdapterInput<'_> {
    pub fn adapter_detail_section(
        &self,
        describe_adapter: impl Fn(&WifiAdapterDetails) -> SectionBody,
    ) -> Section {
        self.details.section(|details| {
            details
                .adapters
                .iter()
                .find(|listed| listed.device == self.adapter.device)
                .map_or_else(
                    || SectionBody {
                        caption: Caption::Uncaptioned,
                        content: SectionContent::Paragraph(
                            "the adapter is no longer listed".into(),
                        ),
                    },
                    &describe_adapter,
                )
        })
    }
}

#[derive(Clone, Copy)]
pub struct WifiAdapterReadings<'parent> {
    pub discovery: &'parent LatestSourceValue<WifiSource>,
    pub gateways: GatewayReadings<'parent>,
}

#[derive(Debug, Clone, Copy)]
pub enum WifiIndicatorMessage {
    ConnectionToggled,
    AllRadiosToggled,
}

pub struct WifiAdapterGroup {
    pub name: NodeName,
    pub adapter: WifiAdapter,
    pub radio_power: RadioPower,
    pub details: LatestSourceValue<WifiDetailsSource>,
    pub indicators: BTreeMap<WifiAdapterIndicatorKey, Box<dyn IndicatorNode<WifiAdapterGroup>>>,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum WifiAdapterMessage {
    Details(Box<Result<WifiDetails, <WifiDetailsSource as Source>::SourceError>>),
    Indicator(KeyedChildEvent<WifiAdapterIndicatorKey, WifiIndicatorMessage>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<WifiAdapterIndicatorKey, WifiIndicatorMessage>> for WifiAdapterMessage {
    fn from(event: KeyedChildEvent<WifiAdapterIndicatorKey, WifiIndicatorMessage>) -> Self {
        WifiAdapterMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for WifiAdapterMessage {
    fn from(message: NodeStateMessage) -> Self {
        WifiAdapterMessage::State(message)
    }
}

impl Index<WifiAdapterIndicatorKey> for WifiAdapterGroup {
    type Output = dyn IndicatorNode<WifiAdapterGroup>;

    fn index(&self, key: WifiAdapterIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for WifiAdapterGroup {
    type ChildKey = WifiAdapterIndicatorKey;
    type Child = dyn IndicatorNode<WifiAdapterGroup>;
    type ChildMessage = WifiIndicatorMessage;
    type ChildInput<'parent> = WifiAdapterInput<'parent>;
    type Message = WifiAdapterMessage;

    fn child_keys(&self) -> impl Iterator<Item = WifiAdapterIndicatorKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for WifiAdapterGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.name.to_string())
    }
}

impl WifiAdapterGroup {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::Broadcast(Weight::Regular).into()
    }

    pub(crate) fn listed_indicators()
    -> BTreeMap<WifiAdapterIndicatorKey, Box<dyn IndicatorNode<WifiAdapterGroup>>> {
        let indicators: [(
            WifiAdapterIndicatorKey,
            Box<dyn IndicatorNode<WifiAdapterGroup>>,
        ); 6] = [
            (
                WifiAdapterIndicatorKey::Signal,
                Box::new(AdapterSignal::default()),
            ),
            (
                WifiAdapterIndicatorKey::Connection,
                Box::new(AdapterConnection::default()),
            ),
            (
                WifiAdapterIndicatorKey::Ipv4Address,
                Box::new(AdapterAddress::from(AddressFamily::Ipv4)),
            ),
            (
                WifiAdapterIndicatorKey::Ipv6Address,
                Box::new(AdapterAddress::from(AddressFamily::Ipv6)),
            ),
            (
                WifiAdapterIndicatorKey::Dns,
                Box::new(AdapterDns::default()),
            ),
            (
                WifiAdapterIndicatorKey::AllRadios,
                Box::new(AllWifiRadios::default()),
            ),
        ];
        BTreeMap::from(indicators)
    }

    #[must_use]
    pub fn new(
        name: NodeName,
        adapter: WifiAdapter,
        radio_power: RadioPower,
        system_bus: &BusLink<SystemBus>,
    ) -> Self {
        let state = GroupState::default();
        Self {
            name,
            adapter,
            radio_power,
            details: LatestSourceValue::default(),
            indicators: Self::listed_indicators(),
            state,
            system_bus: system_bus.clone(),
        }
    }

    #[must_use]
    pub fn details_liveness(&self) -> Liveness {
        self.indicators
            .iter()
            .filter(|(key, _entry)| **key != WifiAdapterIndicatorKey::AllRadios)
            .map(|(key, _entry)| self.liveness_among([key.clone()], &self.state))
            .find(|liveness| *liveness == Liveness::Open)
            .unwrap_or(Liveness::Closed)
    }
}

impl GroupNode for WifiAdapterGroup {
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
    ) -> NodeAction<WifiAdapterMessage> {
        if let Some(wifi) = input.readings.wifi.get() {
            let names =
                ADAPTER_TITLES.group_titles(wifi.adapters.iter().map(|adapter| adapter.attachment));
            if let Some((adapter, name)) = wifi
                .adapters
                .iter()
                .zip(names)
                .find(|(adapter, _name)| adapter.device == self.adapter.device)
            {
                self.name = name;
                self.adapter = adapter.clone();
                self.radio_power = wifi.radio_power;
            }
        }
        NodeAction::None
    }

    fn parent_reading_liveness(&self) -> Liveness {
        self.details_liveness()
    }

    fn child_input<'node>(&'node self, input: NetworkInput<'node>) -> WifiAdapterInput<'node> {
        let readings = WifiAdapterReadings {
            discovery: &input.readings.wifi,
            gateways: input.readings.gateways(),
        };
        WifiAdapterInput {
            adapter: &self.adapter,
            radio_power: self.radio_power,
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
            DrawPlacement::PanelItem => self[WifiAdapterIndicatorKey::Signal].headline_icon(
                WifiAdapterIndicatorKey::Signal,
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
            value: self[WifiAdapterIndicatorKey::Signal].headline_value(
                WifiAdapterIndicatorKey::Signal,
                input,
                config,
                clock,
            ),
            gestures: NodeGestures::default(),
        }
    }

    fn headline_card<'node>(
        &'node self,
        input: NetworkInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        self[WifiAdapterIndicatorKey::Signal].hover_card(self.child_input(input), config, clock)
    }

    fn update(
        &mut self,
        group_key: &NetworkGroupKey,
        message: WifiAdapterMessage,
        input: NetworkInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<WifiAdapterMessage> {
        let readings = WifiAdapterReadings {
            discovery: &input.readings.wifi,
            gateways: input.readings.gateways(),
        };
        match message {
            WifiAdapterMessage::Details(delivery) => {
                self.details.receive(*delivery, clock);
                NodeAction::None
            }
            WifiAdapterMessage::Indicator(KeyedChildEvent { key, event }) => {
                let input = WifiAdapterInput {
                    adapter: &self.adapter,
                    radio_power: self.radio_power,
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
            WifiAdapterMessage::State(message) => {
                self.system_bus.adopt(&message);
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: NetworkInput<'_>,
        _config: &Config,
    ) -> Subscription<WifiAdapterMessage> {
        match self.details_liveness() {
            Liveness::Open => self
                .system_bus
                .subscription(|system_bus| source_subscription(WifiDetailsSource { system_bus }))
                .map(|delivery| WifiAdapterMessage::Details(Box::new(delivery))),
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }
}

impl From<KeyedGroupMessage<NetworkGroupKey, WifiAdapterMessage>> for NetworkMenuMessage {
    fn from(keyed: KeyedGroupMessage<NetworkGroupKey, WifiAdapterMessage>) -> Self {
        let NetworkGroupKey::WifiAdapter(device) = keyed.key else {
            unreachable!("only a Wi-Fi adapter sends Wi-Fi adapter messages")
        };
        NetworkMenuMessage::WifiAdapter(device, keyed.message)
    }
}

impl TryFrom<NetworkMenuMessage> for WifiAdapterMessage {
    type Error = NetworkMenuMessage;

    fn try_from(message: NetworkMenuMessage) -> Result<Self, NetworkMenuMessage> {
        match message {
            NetworkMenuMessage::WifiAdapter(_device, message) => Ok(message),
            other => Err(other),
        }
    }
}
