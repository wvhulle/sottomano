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
    BusLink, CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, IndicatorNode,
    KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeStateMessage, panel_node::PanelNode,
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
    indicator_keys::wifi_adapter_indicators::WifiAdapterIndicatorKey,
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
    adapter_address::AdapterAddress, adapter_connection::AdapterConnection,
    adapter_dns::AdapterDns, adapter_signal::AdapterSignal, all_radios::AllWifiRadios,
};
use crate::network_menu::interface_address_sections::{AddressFamily, GatewayReadings};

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
    pub indicators: ChildNodes<WifiAdapterGroup>,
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
        &self.indicators[key]
    }
}

impl PanelNode for WifiAdapterGroup {
    type ChildKey = WifiAdapterIndicatorKey;
    type Child = dyn IndicatorNode<WifiAdapterGroup>;
    type ChildMessage = WifiIndicatorMessage;
    type ChildInput<'parent> = WifiAdapterInput<'parent>;
    type Message = WifiAdapterMessage;

    fn child_keys(&self) -> impl Iterator<Item = WifiAdapterIndicatorKey> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for WifiAdapterGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.name.to_string())
    }
}

impl WifiAdapterGroup {
    #[must_use]
    pub fn new(
        name: NodeName,
        adapter: WifiAdapter,
        radio_power: RadioPower,
        system_bus: &BusLink<SystemBus>,
    ) -> Self {
        let state = GroupState::from(IndicatorGroupKey::durable(
            IndicatorGroupFamily::WifiAdapters,
            adapter.device.clone(),
        ));
        Self {
            name,
            adapter,
            radio_power,
            details: LatestSourceValue::default(),
            indicators: ChildNodes::default()
                .quiet(
                    &state,
                    WifiAdapterIndicatorKey::Signal,
                    AdapterSignal::default(),
                )
                .quiet(
                    &state,
                    WifiAdapterIndicatorKey::Connection,
                    AdapterConnection::default(),
                )
                .quiet(
                    &state,
                    WifiAdapterIndicatorKey::Ipv4Address,
                    AdapterAddress::from(AddressFamily::Ipv4),
                )
                .quiet(
                    &state,
                    WifiAdapterIndicatorKey::Ipv6Address,
                    AdapterAddress::from(AddressFamily::Ipv6),
                )
                .quiet(&state, WifiAdapterIndicatorKey::Dns, AdapterDns::default())
                .quiet(
                    &state,
                    WifiAdapterIndicatorKey::AllRadios,
                    AllWifiRadios::default(),
                ),
            state,
            system_bus: system_bus.clone(),
        }
    }

    fn input<'parent>(
        &'parent self,
        readings: WifiAdapterReadings<'parent>,
    ) -> WifiAdapterInput<'parent> {
        WifiAdapterInput {
            adapter: &self.adapter,
            radio_power: self.radio_power,
            discovery: readings.discovery,
            details: &self.details,
            gateways: readings.gateways,
            system_bus: &self.system_bus,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        readings: WifiAdapterReadings<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, WifiAdapterMessage>> {
        self.indicators
            .menu_rows(self.input(readings), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        readings: WifiAdapterReadings<'node>,
    ) -> Element<'node, WifiAdapterMessage> {
        let input = self.input(readings);
        let icon = match placement {
            DrawPlacement::PanelItem => {
                self.indicators
                    .icon(WifiAdapterIndicatorKey::Signal, input, config, clock)
            }
            DrawPlacement::GroupRow(_)
            | DrawPlacement::IndicatorRow(_)
            | DrawPlacement::Handle(_) => IconGlyph::from(Phosphor::Broadcast(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color),
        };
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon,
                value: self
                    .indicators
                    .value(WifiAdapterIndicatorKey::Signal, input, config, clock),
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
        message: WifiAdapterMessage,
        readings: WifiAdapterReadings<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<WifiAdapterMessage> {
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
                self.indicators
                    .update(key, event, input, &self.state, config, clock)
            }
            WifiAdapterMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    #[must_use]
    pub fn details_liveness(&self) -> Liveness {
        self.indicators
            .entries
            .iter()
            .filter(|(key, _entry)| **key != WifiAdapterIndicatorKey::AllRadios)
            .map(|(key, _entry)| self.indicators.liveness(key.clone(), &self.state))
            .find(|liveness| *liveness == Liveness::Open)
            .unwrap_or(Liveness::Closed)
    }

    pub fn subscription(&self) -> Subscription<WifiAdapterMessage> {
        match self.details_liveness() {
            Liveness::Open => self
                .system_bus
                .subscription(|system_bus| source_subscription(WifiDetailsSource { system_bus }))
                .map(|delivery| WifiAdapterMessage::Details(Box::new(delivery))),
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }

    #[must_use]
    pub fn card(
        &self,
        readings: WifiAdapterReadings<'_>,
        row: &NodeName,
        config: &Config,
        clock: Clock,
    ) -> CardOffer {
        let headline = NodeName::Named(WifiAdapterIndicatorKey::Signal.to_string().into());
        self.indicators.named_card(
            self.state.headline_row(row, &headline),
            self.input(readings),
            config,
            clock,
        )
    }
}
