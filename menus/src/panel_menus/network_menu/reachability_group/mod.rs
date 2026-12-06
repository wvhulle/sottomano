use iced::{Element, Subscription, Task};
use sottomano_surfaces::{
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_system_readings::SnapshotSource;
use sottomano_toml_config::Config;

use self::{
    connectivity_state_row::{CONNECTIVITY_GLYPH, ConnectivityStateRow},
    internet_latency_row::InternetLatencyRow,
    network_throughput_row::NetworkThroughputRow,
};
use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
            source_node::SourceNode,
        },
    },
    group_menus::group_menu_state::GroupMenuState,
};

mod connectivity_state_row;
mod internet_latency_row;
mod metered_volume_tally;
mod network_throughput_row;
mod sqlite_daily_metered_traffic;

use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
};
use sottomano_system_readings::{
    SnapshotDelivery,
    network_connectivity::{
        icmp_internet_latency::InternetLatency, interface_throughput::InterfaceThroughput,
        nm_uplink_connectivity::UplinkConnectivity,
    },
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
};
use sottomano_toml_config::panel_menus::network_menu::reachability::ReachabilityConfig;

use self::connectivity_state_row::uplink_connectivity_indicator;
use crate::{
    group_indicators::subscribed_snapshot::SubscribedSnapshot,
    panel_menus::{
        menu_routing::PanelMenusMessage,
        network_menu::reachability_group::{
            metered_volume_tally::{MeteredVolumeTally, TallyFollowUp},
            sqlite_daily_metered_traffic::MeteredVolumeTotals,
        },
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReachabilityBusRequest {
    Refresh,
}

#[derive(Debug, Clone, Copy)]
pub enum ReachabilityInteraction {
    OnBuses(ReachabilityBusRequest),
}

#[derive(Default)]
pub struct ReachabilityGroup {
    throughput: SubscribedSnapshot<InterfaceThroughput>,
    latency: SubscribedSnapshot<InternetLatency>,
    connectivity: SubscribedSnapshot<UplinkConnectivity>,
    metered_volume: MeteredVolumeTally,
}

#[derive(Debug)]
pub enum ReachabilityMessage {
    Throughput(SnapshotDelivery<InterfaceThroughput>),
    Latency(SnapshotDelivery<InternetLatency>),
    Connectivity(SnapshotDelivery<UplinkConnectivity>),
    MeteredTotalsLoaded(MeteredVolumeTotals),
}

impl ReachabilityGroup {
    pub fn subscription(&self, buses: &DesktopBuses) -> Subscription<ReachabilityMessage> {
        Subscription::batch([
            snapshot_subscription::<InterfaceThroughput>(buses.clone())
                .map(ReachabilityMessage::Throughput),
            snapshot_subscription::<UplinkConnectivity>(buses.clone())
                .map(ReachabilityMessage::Connectivity),
        ])
    }

    pub fn on_buses(
        request: ReachabilityBusRequest,
        buses: &DesktopBuses,
    ) -> Task<ReachabilityMessage> {
        let ReachabilityBusRequest::Refresh = request;
        first_delivery::<InterfaceThroughput>(buses.clone()).map(ReachabilityMessage::Throughput)
    }

    pub fn update(
        &mut self,
        message: ReachabilityMessage,
        config: &ReachabilityConfig,
        clock: Clock,
    ) -> Task<ReachabilityMessage> {
        match message {
            ReachabilityMessage::Throughput(delivery) => {
                self.throughput.receive(delivery, clock);
                return self.tally_metered_volume(config, clock);
            }
            ReachabilityMessage::Latency(delivery) => self.latency.receive(delivery, clock),
            ReachabilityMessage::Connectivity(delivery) => {
                self.connectivity.receive(delivery, clock);
            }
            ReachabilityMessage::MeteredTotalsLoaded(loaded) => {
                self.metered_volume.totals_loaded(loaded, clock.instant);
            }
        }
        Task::none()
    }

    pub fn interact(&mut self, interaction: ReachabilityInteraction) -> Task<ReachabilityMessage> {
        match interaction {
            ReachabilityInteraction::OnBuses(_) => {}
        }
        Task::none()
    }

    fn tally_metered_volume(
        &mut self,
        config: &ReachabilityConfig,
        clock: Clock,
    ) -> Task<ReachabilityMessage> {
        let Some(throughput) = self.throughput.get() else {
            return Task::none();
        };
        let today = clock.local().date_naive();
        let cycle_start_day = config.cycle_start_day();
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

#[derive(Clone, Copy)]
pub struct ReachabilityGroupNode<'model> {
    pub reachability: &'model ReachabilityGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> ReachabilityGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::Reachability)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::Reachability.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::sole(
            IndicatorGroupFamily::Reachability,
            self.reachability
                .connectivity
                .indicator(
                    |held_snapshot| uplink_connectivity_indicator(held_snapshot),
                    CONNECTIVITY_GLYPH.into(),
                )
                .with_headline_glyph(Phosphor::GlobeSimple(Weight::Regular).into()),
        )
    }
}

impl<'model> PanelNode<'model> for ReachabilityGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let reachability = self.reachability;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        reachability
            .connectivity_rows()
            .into_iter()
            .map(|indicator| {
                Box::new(ConnectivityStateRow { group, indicator }) as BoxedNode<'model>
            })
            .chain(
                reachability
                    .network_throughput_rows()
                    .into_iter()
                    .map(|indicator| {
                        Box::new(NetworkThroughputRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                reachability
                    .internet_latency_rows()
                    .into_iter()
                    .map(|indicator| {
                        Box::new(InternetLatencyRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain([Box::new(SourceNode {
                key: NodeKey::Source {
                    owner: Box::new(self.key()),
                    source: InternetLatency::NAME,
                },
                liveness: Liveness::Pinned,
                subscribe: move || {
                    snapshot_subscription::<InternetLatency>(
                        group.config.panel_menus.network.reachability.latency_target,
                    )
                    .map(ReachabilityMessage::Latency)
                    .map(PanelMenusMessage::from)
                },
            }) as BoxedNode<'model>])
            .chain(headline_card_sources)
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
