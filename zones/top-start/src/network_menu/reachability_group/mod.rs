use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::{Subscription, Task};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, DrawPlacement, GroupHeadline, GroupNode, GroupState, IndicatorNode,
    KeyedChildEvent, KeyedGroupMessage, NodeAction, NodeGestures, NodeStateMessage,
    group_state_changed, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::reachability_indicators::ReachabilityIndicatorKey,
    menu_handles::menu_group_keys::NetworkGroupKey,
};
use sottomano_system_readings::{
    Source,
    network_connectivity::{
        icmp_internet_latency::{InternetLatency, InternetLatencySource},
        interface_throughput::{
            InterfaceThroughput, InterfaceThroughputSource, NetworkTrafficDirection,
            ThroughputUplink, ThroughputUplinkSource,
        },
        nm_uplink_connectivity::{UplinkConnectivity, UplinkConnectivitySource},
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use self::{
    connectivity_state::UplinkState,
    internet_latency::InternetRoundTrip,
    metered_volume_tally::{MeteredVolumeTally, TallyFollowUp},
    network_throughput::DirectionThroughput,
    sqlite_daily_metered_traffic::MeteredVolumeTotals,
};
use crate::network_menu::{NetworkInput, NetworkMenu, menu_routing::NetworkMenuMessage};

mod connectivity_state;
mod internet_latency;
mod metered_volume_tally;
mod network_throughput;
mod sqlite_daily_metered_traffic;

pub struct ReachabilityGroup {
    pub throughput: LatestSourceValue<InterfaceThroughputSource>,
    pub uplink: LatestSourceValue<ThroughputUplinkSource>,
    pub metered_volume: MeteredVolumeTally,
    pub indicators: BTreeMap<ReachabilityIndicatorKey, Box<dyn IndicatorNode<ReachabilityGroup>>>,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Clone, Copy)]
pub struct ReachabilityInput<'parent> {
    pub throughput: &'parent LatestSourceValue<InterfaceThroughputSource>,
    pub metered_volume: &'parent MeteredVolumeTally,
    pub system_bus: &'parent BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum ReachabilityIndicatorMessage {
    Connectivity(Result<UplinkConnectivity, <UplinkConnectivitySource as Source>::SourceError>),
    Latency(Result<InternetLatency, <InternetLatencySource as Source>::SourceError>),
}

#[derive(Debug, Clone)]
pub enum ReachabilityMessage {
    Uplink(Result<ThroughputUplink, <ThroughputUplinkSource as Source>::SourceError>),
    Throughput(Result<InterfaceThroughput, <InterfaceThroughputSource as Source>::SourceError>),
    MeteredTotalsLoaded(MeteredVolumeTotals),
    Indicator(KeyedChildEvent<ReachabilityIndicatorKey, ReachabilityIndicatorMessage>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<ReachabilityIndicatorKey, ReachabilityIndicatorMessage>>
    for ReachabilityMessage
{
    fn from(
        event: KeyedChildEvent<ReachabilityIndicatorKey, ReachabilityIndicatorMessage>,
    ) -> Self {
        ReachabilityMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for ReachabilityMessage {
    fn from(message: NodeStateMessage) -> Self {
        ReachabilityMessage::State(message)
    }
}

impl Index<ReachabilityIndicatorKey> for ReachabilityGroup {
    type Output = dyn IndicatorNode<ReachabilityGroup>;

    fn index(&self, key: ReachabilityIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for ReachabilityGroup {
    type ChildKey = ReachabilityIndicatorKey;
    type Child = dyn IndicatorNode<ReachabilityGroup>;
    type ChildMessage = ReachabilityIndicatorMessage;
    type ChildInput<'parent> = ReachabilityInput<'parent>;
    type Message = ReachabilityMessage;

    fn child_keys(&self) -> impl Iterator<Item = ReachabilityIndicatorKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for ReachabilityGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Reachability.title())
    }
}

impl Default for ReachabilityGroup {
    fn default() -> Self {
        let state = GroupState::default();
        Self {
            system_bus: BusLink::Connecting,
            throughput: LatestSourceValue::default(),
            uplink: LatestSourceValue::default(),
            metered_volume: MeteredVolumeTally::default(),
            indicators: {
                let indicators: [(
                    ReachabilityIndicatorKey,
                    Box<dyn IndicatorNode<ReachabilityGroup>>,
                ); 4] = [
                    (
                        ReachabilityIndicatorKey::UplinkConnectivity,
                        Box::new(UplinkState::default()),
                    ),
                    (
                        ReachabilityIndicatorKey::Download,
                        Box::new(DirectionThroughput::from(NetworkTrafficDirection::Download)),
                    ),
                    (
                        ReachabilityIndicatorKey::Upload,
                        Box::new(DirectionThroughput::from(NetworkTrafficDirection::Upload)),
                    ),
                    (
                        ReachabilityIndicatorKey::InternetLatency,
                        Box::new(InternetRoundTrip::default()),
                    ),
                ];
                BTreeMap::from(indicators)
            },
            state,
        }
    }
}

impl ReachabilityGroup {
    fn tally_metered_volume(&mut self, config: &Config, clock: Clock) -> Task<ReachabilityMessage> {
        let Some(throughput) = self.throughput.get() else {
            return Task::none();
        };
        let today = clock.local().date_naive();
        let cycle_start_day = config.panel_menus.network.reachability.cycle_start_day();
        match self.metered_volume.observe(throughput, clock.instant) {
            TallyFollowUp::Nothing => Task::none(),
            TallyFollowUp::LoadTotals => {
                Task::future(sqlite_daily_metered_traffic::load(today, cycle_start_day))
                    .map(ReachabilityMessage::MeteredTotalsLoaded)
            }
            TallyFollowUp::SaveUnsaved(transferred) => Task::future(
                sqlite_daily_metered_traffic::add_and_reload(today, cycle_start_day, transferred),
            )
            .map(ReachabilityMessage::MeteredTotalsLoaded),
        }
    }
}

impl GroupNode for ReachabilityGroup {
    type Parent = NetworkMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, _input: NetworkInput<'node>) -> ReachabilityInput<'node> {
        ReachabilityInput {
            throughput: &self.throughput,
            metered_volume: &self.metered_volume,
            system_bus: &self.system_bus,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::GlobeSimple(Weight::Regular).into()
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
            DrawPlacement::PanelItem => self[ReachabilityIndicatorKey::UplinkConnectivity]
                .headline_icon(
                    ReachabilityIndicatorKey::UplinkConnectivity,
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
            value: self[ReachabilityIndicatorKey::UplinkConnectivity].headline_value(
                ReachabilityIndicatorKey::UplinkConnectivity,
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
        self[ReachabilityIndicatorKey::UplinkConnectivity].hover_card(
            self.child_input(input),
            config,
            clock,
        )
    }

    fn update(
        &mut self,
        group_key: &NetworkGroupKey,
        message: ReachabilityMessage,
        _input: NetworkInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ReachabilityMessage> {
        match message {
            ReachabilityMessage::Uplink(delivery) => {
                self.uplink.receive(delivery, clock);
                match self.uplink.get() {
                    Some(_) => self.throughput.inputs_found(),
                    None => self.throughput.inputs_missing(),
                }
                NodeAction::None
            }
            ReachabilityMessage::Throughput(delivery) => {
                self.throughput.receive(delivery, clock);
                self.tally_metered_volume(config, clock).into()
            }
            ReachabilityMessage::MeteredTotalsLoaded(loaded) => {
                self.metered_volume.totals_loaded(loaded, clock.instant);
                NodeAction::None
            }
            ReachabilityMessage::Indicator(KeyedChildEvent { key, event }) => {
                let input = ReachabilityInput {
                    throughput: &self.throughput,
                    metered_volume: &self.metered_volume,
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
            ReachabilityMessage::State(message) => {
                self.system_bus.adopt(&message);
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        input: NetworkInput<'_>,
        config: &Config,
    ) -> Subscription<ReachabilityMessage> {
        Subscription::batch([
            self.system_bus
                .subscription(|system_bus| {
                    source_subscription(ThroughputUplinkSource { system_bus })
                })
                .map(ReachabilityMessage::Uplink),
            self.uplink
                .get()
                .map_or_else(Subscription::none, |uplink| {
                    source_subscription(InterfaceThroughputSource {
                        uplink: uplink.clone(),
                    })
                })
                .map(ReachabilityMessage::Throughput),
            self.indicator_subscriptions(self.child_input(input), &self.state, config),
        ])
    }
}

impl From<KeyedGroupMessage<NetworkGroupKey, ReachabilityMessage>> for NetworkMenuMessage {
    fn from(keyed: KeyedGroupMessage<NetworkGroupKey, ReachabilityMessage>) -> Self {
        NetworkMenuMessage::Reachability(keyed.message)
    }
}

impl TryFrom<NetworkMenuMessage> for ReachabilityMessage {
    type Error = NetworkMenuMessage;

    fn try_from(message: NetworkMenuMessage) -> Result<Self, NetworkMenuMessage> {
        match message {
            NetworkMenuMessage::Reachability(message) => Ok(message),
            other => Err(other),
        }
    }
}
