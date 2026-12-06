use iced::{Subscription, Task};
use sottomano_surfaces::indicator_group_identity::{
    IndicatorGroupFamily, IndicatorGroupIdentity, NodeName,
};
use sottomano_system_readings::network_connectivity::interface_throughput::NetworkTrafficDirection;
use sottomano_toml_config::Config;

use self::{
    connectivity_state::UplinkState, internet_latency::InternetRoundTrip,
    network_throughput::DirectionThroughput,
};
use crate::group_indicators::{
    indicator_drawing::NodeIcon,
    panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
};

mod connectivity_state;
mod internet_latency;
mod metered_volume_tally;
mod network_throughput;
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

use crate::{
    group_indicators::subscribed_snapshot::SubscribedSnapshot,
    panel_menus::network_menu::reachability_group::{
        metered_volume_tally::{MeteredVolumeTally, TallyFollowUp},
        sqlite_daily_metered_traffic::MeteredVolumeTotals,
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

impl<'model> PanelNode<'model> for &'model ReachabilityGroup {
    type Message = ReachabilityMessage;
    type Interaction = ReachabilityInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Reachability.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::GlobeSimple(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let reachability = *self;
        vec![
            ErasedIndicator(UplinkState { reachability }).into(),
            ErasedIndicator(DirectionThroughput {
                reachability,
                direction: NetworkTrafficDirection::Download,
            })
            .into(),
            ErasedIndicator(DirectionThroughput {
                reachability,
                direction: NetworkTrafficDirection::Upload,
            })
            .into(),
            ErasedIndicator(InternetRoundTrip { reachability }).into(),
        ]
    }
}

impl<'model> IndicatorGroup<'model> for &'model ReachabilityGroup {
    type Headline = ErasedIndicator<UplinkState<'model>>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::Reachability)
    }

    fn headline(&self) -> ErasedIndicator<UplinkState<'model>> {
        ErasedIndicator(UplinkState { reachability: self })
    }
}
