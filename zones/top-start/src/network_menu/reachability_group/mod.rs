use std::sync::Arc;

use corredo::{
    engagement::Engagement,
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription, Task,
    widget::{Row, row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    AlertDeclaration, BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction,
    NodeStateMessage, PanelItem, PanelNode, PinState, Presence,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{polled_subscription, pushed_subscription},
        clock::Clock,
    },
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::shown_hover_card::{AlertWatch, HoverCard},
        latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    Source,
    network_connectivity::{
        icmp_internet_latency::InternetLatencySource,
        interface_throughput::{
            InterfaceThroughput, InterfaceThroughputSource, NetworkTrafficDirection,
            ThroughputUplink, ThroughputUplinkSource,
        },
        nm_uplink_connectivity::UplinkConnectivitySource,
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use self::{
    connectivity_state::{UplinkState, UplinkStateMessage},
    internet_latency::{InternetRoundTrip, InternetRoundTripMessage},
    metered_volume_tally::{MeteredVolumeTally, TallyFollowUp},
    network_throughput::{DirectionThroughput, ThroughputFromParent},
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
    pub uplink_state: UplinkState,
    pub download: DirectionThroughput,
    pub upload: DirectionThroughput,
    pub internet_round_trip: InternetRoundTrip,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum ReachabilityMessage {
    Uplink(Result<Arc<ThroughputUplink>, <ThroughputUplinkSource as Source>::SourceError>),
    Throughput(
        Result<Arc<InterfaceThroughput>, <InterfaceThroughputSource as Source>::SourceError>,
    ),
    MeteredTotalsLoaded(MeteredVolumeTotals),
    UplinkState(UplinkStateMessage),
    Download(NodeStateMessage),
    Upload(NodeStateMessage),
    InternetRoundTrip(InternetRoundTripMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ReachabilityMessage {
    fn from(message: NodeStateMessage) -> Self {
        ReachabilityMessage::State(message)
    }
}

impl Default for ReachabilityGroup {
    fn default() -> Self {
        let state = GroupState {
            alerting: AlertDeclaration::Declared,
            ..GroupState::from(IndicatorGroupIdentity::sole(
                IndicatorGroupFamily::Reachability,
            ))
        };
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        Self {
            system_bus: BusLink::Connecting,
            throughput: LatestSourceValue::default(),
            uplink: LatestSourceValue::default(),
            metered_volume: MeteredVolumeTally::default(),
            uplink_state: UplinkState {
                system_bus: BusLink::Connecting,
                connectivity: LatestSourceValue::default(),
                state: IndicatorState {
                    alerting: AlertDeclaration::Declared,
                    default_watch: AlertWatch::Watched,
                    ..row_state(UplinkConnectivitySource::NAME)
                },
            },
            download: DirectionThroughput {
                direction: NetworkTrafficDirection::Download,
                state: row_state("Download"),
            },
            upload: DirectionThroughput {
                direction: NetworkTrafficDirection::Upload,
                state: row_state("Upload"),
            },
            internet_round_trip: InternetRoundTrip {
                latency: LatestSourceValue::default(),
                state: IndicatorState {
                    alerting: AlertDeclaration::Declared,
                    ..row_state(InternetLatencySource::NAME)
                },
            },
            state,
        }
    }
}

impl ReachabilityGroup {
    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
    ) -> Element<'node, ReachabilityMessage> {
        self.uplink_state
            .view(config, clock, place, (), &self.state)
            .map(ReachabilityMessage::UplinkState)
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        shown: impl Fn(&IndicatorState) -> bool,
        placed: impl Fn(&IndicatorState, Element<'node, ReachabilityMessage>) -> Placed,
    ) -> Vec<Placed> {
        let input = self.throughput_input();
        let uplink_row = shown(&self.uplink_state.state).then(|| {
            placed(
                &self.uplink_state.state,
                self.uplink_state
                    .view(config, clock, place, (), &self.state)
                    .map(ReachabilityMessage::UplinkState),
            )
        });
        let throughput_rows = [&self.download, &self.upload]
            .into_iter()
            .filter(|direction| {
                direction.presence(&self.throughput) == Presence::Listed && shown(&direction.state)
            })
            .map(|direction| match direction.direction {
                NetworkTrafficDirection::Download => placed(
                    &direction.state,
                    direction
                        .view(config, clock, place, input, &self.state)
                        .map(ReachabilityMessage::Download),
                ),
                NetworkTrafficDirection::Upload => placed(
                    &direction.state,
                    direction
                        .view(config, clock, place, input, &self.state)
                        .map(ReachabilityMessage::Upload),
                ),
            });
        let round_trip_row = shown(&self.internet_round_trip.state).then(|| {
            placed(
                &self.internet_round_trip.state,
                self.internet_round_trip
                    .view(config, clock, place, (), &self.state)
                    .map(ReachabilityMessage::InternetRoundTrip),
            )
        });
        uplink_row
            .into_iter()
            .chain(throughput_rows)
            .chain(round_trip_row)
            .collect()
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ReachabilityMessage>> {
        self.placed_rows(
            config,
            clock,
            DrawPlacement::MenuRow(layout),
            |_| true,
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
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

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ReachabilityMessage> {
        NodeAction::Batch(vec![
            self.uplink_state
                .update(
                    UplinkStateMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(ReachabilityMessage::UplinkState),
            self.download
                .update(message.clone(), config, clock, &self.state)
                .map(ReachabilityMessage::Download),
            self.upload
                .update(message.clone(), config, clock, &self.state)
                .map(ReachabilityMessage::Upload),
            self.internet_round_trip
                .update(
                    InternetRoundTripMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(ReachabilityMessage::InternetRoundTrip),
        ])
    }
}

impl PanelNode for ReachabilityGroup {
    type Message = ReachabilityMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ReachabilityMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, ReachabilityMessage> {
            IconGlyph::from(Phosphor::GlobeSimple(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.headline_view(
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
                            self.uplink_state
                                .icon_view(config)
                                .map(ReachabilityMessage::UplinkState),
                        )
                        .value(
                            self.uplink_state
                                .value_view(config)
                                .map(ReachabilityMessage::UplinkState),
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
        message: ReachabilityMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ReachabilityMessage> {
        match message {
            ReachabilityMessage::Uplink(delivery) => {
                self.uplink.receive_pushed(delivery);
                match self.uplink.get() {
                    Some(_) => self.throughput.inputs_found(),
                    None => self.throughput.inputs_missing(),
                }
                NodeAction::None
            }
            ReachabilityMessage::Throughput(delivery) => {
                self.throughput.receive_polled(delivery, clock);
                self.tally_metered_volume(config, clock).into()
            }
            ReachabilityMessage::MeteredTotalsLoaded(loaded) => {
                self.metered_volume.totals_loaded(loaded, clock.instant);
                NodeAction::None
            }
            ReachabilityMessage::UplinkState(message) => self
                .uplink_state
                .update(message, config, clock, &self.state)
                .map(ReachabilityMessage::UplinkState),
            ReachabilityMessage::Download(message) => self
                .download
                .update(message, config, clock, &self.state)
                .map(ReachabilityMessage::Download),
            ReachabilityMessage::Upload(message) => self
                .upload
                .update(message, config, clock, &self.state)
                .map(ReachabilityMessage::Upload),
            ReachabilityMessage::InternetRoundTrip(message) => self
                .internet_round_trip
                .update(message, config, clock, &self.state)
                .map(ReachabilityMessage::InternetRoundTrip),
            ReachabilityMessage::State(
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
            ReachabilityMessage::State(message) => {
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
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<ReachabilityMessage> {
        Subscription::batch([
            self.system_bus
                .subscription(|system_bus| {
                    pushed_subscription(ThroughputUplinkSource { system_bus })
                })
                .map(ReachabilityMessage::Uplink),
            self.uplink
                .get()
                .map_or_else(Subscription::none, |uplink| {
                    polled_subscription(InterfaceThroughputSource {
                        uplink: uplink.clone(),
                    })
                })
                .map(ReachabilityMessage::Throughput),
            self.uplink_state
                .subscription(config, &self.state)
                .map(ReachabilityMessage::UplinkState),
            self.internet_round_trip
                .subscription(config, &self.state)
                .map(ReachabilityMessage::InternetRoundTrip),
        ])
    }
}

impl ReachabilityGroup {
    fn throughput_input(&self) -> ThroughputFromParent<'_> {
        ThroughputFromParent {
            throughput: &self.throughput,
            metered_volume: &self.metered_volume,
        }
    }

    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Reachability.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        let headline_name = self.uplink_state.name();
        let row = self.state.headline_row(row, &headline_name);
        let input = self.throughput_input();
        match row {
            name if *name == self.uplink_state.name() => {
                Some(self.uplink_state.hover_card(config, clock, (), &self.state))
            }
            name if *name == self.download.name() => {
                Some(self.download.hover_card(config, clock, input, &self.state))
            }
            name if *name == self.upload.name() => {
                Some(self.upload.hover_card(config, clock, input, &self.state))
            }
            name if *name == self.internet_round_trip.name() => Some(
                self.internet_round_trip
                    .hover_card(config, clock, (), &self.state),
            ),
            _ => None,
        }
    }
}
