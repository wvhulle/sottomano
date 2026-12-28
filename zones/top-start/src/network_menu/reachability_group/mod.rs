use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription, Task};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, IndicatorNode,
    KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::reachability_indicators::ReachabilityIndicatorKey,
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

mod connectivity_state;
mod internet_latency;
mod metered_volume_tally;
mod network_throughput;
mod sqlite_daily_metered_traffic;

pub struct ReachabilityGroup {
    pub throughput: LatestSourceValue<InterfaceThroughputSource>,
    pub uplink: LatestSourceValue<ThroughputUplinkSource>,
    pub metered_volume: MeteredVolumeTally,
    pub indicators: ChildNodes<ReachabilityGroup>,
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
        &self.indicators[key]
    }
}

impl PanelNode for ReachabilityGroup {
    type ChildKey = ReachabilityIndicatorKey;
    type Child = dyn IndicatorNode<ReachabilityGroup>;
    type ChildMessage = ReachabilityIndicatorMessage;
    type ChildInput<'parent> = ReachabilityInput<'parent>;
    type Message = ReachabilityMessage;

    fn child_keys(&self) -> impl Iterator<Item = ReachabilityIndicatorKey> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for ReachabilityGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Reachability.title())
    }
}

impl Default for ReachabilityGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::Reachability));
        Self {
            system_bus: BusLink::Connecting,
            throughput: LatestSourceValue::default(),
            uplink: LatestSourceValue::default(),
            metered_volume: MeteredVolumeTally::default(),
            indicators: ChildNodes::default()
                .quiet(
                    &state,
                    ReachabilityIndicatorKey::UplinkConnectivity,
                    UplinkState::default(),
                )
                .quiet(
                    &state,
                    ReachabilityIndicatorKey::Download,
                    DirectionThroughput::from(NetworkTrafficDirection::Download),
                )
                .quiet(
                    &state,
                    ReachabilityIndicatorKey::Upload,
                    DirectionThroughput::from(NetworkTrafficDirection::Upload),
                )
                .quiet(
                    &state,
                    ReachabilityIndicatorKey::InternetLatency,
                    InternetRoundTrip::default(),
                ),
            state,
        }
    }
}

impl ReachabilityGroup {
    fn input(&self) -> ReachabilityInput<'_> {
        ReachabilityInput {
            throughput: &self.throughput,
            metered_volume: &self.metered_volume,
            system_bus: &self.system_bus,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ReachabilityMessage>> {
        self.indicators
            .menu_rows(self.input(), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, ReachabilityMessage> {
        let input = self.input();
        let icon = match placement {
            DrawPlacement::PanelItem => self.indicators.icon(
                ReachabilityIndicatorKey::UplinkConnectivity,
                input,
                config,
                clock,
            ),
            DrawPlacement::GroupRow(_)
            | DrawPlacement::IndicatorRow(_)
            | DrawPlacement::Handle(_) => IconGlyph::from(Phosphor::GlobeSimple(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color),
        };
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon,
                value: self.indicators.value(
                    ReachabilityIndicatorKey::UplinkConnectivity,
                    input,
                    config,
                    clock,
                ),
                gestures: NodeGestures::default(),
            },
            input,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        let headline = NodeName::Named(
            ReachabilityIndicatorKey::UplinkConnectivity
                .to_string()
                .into(),
        );
        self.indicators.named_card(
            self.state.headline_row(row, &headline),
            self.input(),
            config,
            clock,
        )
    }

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

    pub fn update(
        &mut self,
        message: ReachabilityMessage,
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
                self.indicators
                    .update(key, event, input, &self.state, config, clock)
            }
            ReachabilityMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self, config: &Config) -> Subscription<ReachabilityMessage> {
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
            self.indicators
                .subscription(self.input(), &self.state, config),
        ])
    }
}
