use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription, Task,
    widget::{Row, row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::hover_card_source_delivery::AlertWatch,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    SnapshotDelivery, SnapshotSource,
    network_connectivity::{
        icmp_internet_latency::InternetLatency,
        interface_throughput::{InterfaceThroughput, NetworkTrafficDirection},
        nm_uplink_connectivity::UplinkConnectivity,
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use self::{
    connectivity_state::{UplinkState, UplinkStateMessage},
    internet_latency::{InternetRoundTrip, InternetRoundTripMessage},
    metered_volume_tally::{MeteredVolumeTally, TallyFollowUp},
    network_throughput::DirectionThroughput,
    sqlite_daily_metered_traffic::MeteredVolumeTotals,
};
use crate::group_indicators::{
    node_tree::{
        AlertDeclaration, BusLink, GroupState, IndicatorState, NodeAction, NodeCard, NodeFeed,
        NodePlace, NodeStateMessage, PanelItem, PanelNode, PinState, Presence,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

mod connectivity_state;
mod internet_latency;
mod metered_volume_tally;
mod network_throughput;
mod sqlite_daily_metered_traffic;

pub struct ReachabilityReadings {
    pub throughput: SubscribedSnapshot<InterfaceThroughput>,
    pub metered_volume: MeteredVolumeTally,
}

#[derive(Clone, Copy)]
pub struct ReachabilityRowInput<'input> {
    pub readings: &'input ReachabilityReadings,
    pub place: NodePlace,
}

pub struct ReachabilityGroup {
    pub readings: ReachabilityReadings,
    pub uplink_state: UplinkState,
    pub download: DirectionThroughput,
    pub upload: DirectionThroughput,
    pub internet_round_trip: InternetRoundTrip,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum ReachabilityMessage {
    Throughput(SnapshotDelivery<InterfaceThroughput>),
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
        let row_state = |name| IndicatorState::from(state.row_key(NodeName::fixed(name)));
        Self {
            system_bus: BusLink::Disconnected,
            readings: ReachabilityReadings {
                throughput: SubscribedSnapshot::default(),
                metered_volume: MeteredVolumeTally::default(),
            },
            uplink_state: UplinkState {
                system_bus: BusLink::Disconnected,
                connectivity: SubscribedSnapshot::default(),
                state: IndicatorState {
                    alerting: AlertDeclaration::Declared,
                    default_watch: AlertWatch::Watched,
                    ..row_state(UplinkConnectivity::NAME)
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
                latency: SubscribedSnapshot::default(),
                state: IndicatorState {
                    alerting: AlertDeclaration::Declared,
                    ..row_state(InternetLatency::NAME)
                },
            },
            state,
        }
    }
}

impl ReachabilityGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Reachability.title())
    }

    fn row_input(&self, place: NodePlace) -> ReachabilityRowInput<'_> {
        ReachabilityRowInput {
            readings: &self.readings,
            place,
        }
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, ReachabilityMessage> {
        IconGlyph::from(Phosphor::GlobeSimple(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, ReachabilityMessage> {
        self.uplink_state
            .view(config, clock, place)
            .map(ReachabilityMessage::UplinkState)
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
        shown: impl Fn(&IndicatorState) -> bool,
        placed: impl Fn(&IndicatorState, Element<'node, ReachabilityMessage>) -> Placed,
    ) -> Vec<Placed> {
        let input = self.row_input(place);
        let uplink_row = shown(&self.uplink_state.state).then(|| {
            placed(
                &self.uplink_state.state,
                self.uplink_state
                    .view(config, clock, place)
                    .map(ReachabilityMessage::UplinkState),
            )
        });
        let throughput_rows = [&self.download, &self.upload]
            .into_iter()
            .filter(|direction| {
                direction.presence(&self.readings) == Presence::Listed && shown(&direction.state)
            })
            .map(|direction| match direction.direction {
                NetworkTrafficDirection::Download => placed(
                    &direction.state,
                    direction
                        .view(config, clock, input)
                        .map(ReachabilityMessage::Download),
                ),
                NetworkTrafficDirection::Upload => placed(
                    &direction.state,
                    direction
                        .view(config, clock, input)
                        .map(ReachabilityMessage::Upload),
                ),
            });
        let round_trip_row = shown(&self.internet_round_trip.state).then(|| {
            placed(
                &self.internet_round_trip.state,
                self.internet_round_trip
                    .view(config, clock, place)
                    .map(ReachabilityMessage::InternetRoundTrip),
            )
        });
        uplink_row
            .into_iter()
            .chain(throughput_rows)
            .chain(round_trip_row)
            .collect()
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ReachabilityMessage>> {
        self.placed_rows(
            config,
            clock,
            NodePlace::MenuRow(layout),
            |_| true,
            IndicatorState::menu_item,
        )
    }

    #[must_use]
    pub fn card(&self, config: &Config, row: &NodeName) -> NodeCard {
        let headline_name = self.uplink_state.name();
        let row = self.state.headline_row(row, &headline_name);
        let readings = &self.readings;
        let input = self.row_input(NodePlace::PanelItem);
        match row {
            name if *name == self.uplink_state.name() => NodeCard::described(
                self.uplink_state.sections(),
                &self.uplink_state.gestures(config, NodePlace::PanelItem),
            ),
            name if *name == self.download.name() => NodeCard::described(
                self.download.sections(readings),
                &self.download.gestures(config, input),
            ),
            name if *name == self.upload.name() => NodeCard::described(
                self.upload.sections(readings),
                &self.upload.gestures(config, input),
            ),
            name if *name == self.internet_round_trip.name() => NodeCard::described(
                self.internet_round_trip.sections(),
                &self
                    .internet_round_trip
                    .gestures(config, NodePlace::PanelItem),
            ),
            _ => NodeCard {
                sections: Vec::new(),
                press_actions: Vec::new(),
            },
        }
    }

    fn tally_metered_volume(&mut self, config: &Config, clock: Clock) -> Task<ReachabilityMessage> {
        let Some(throughput) = self.readings.throughput.get() else {
            return Task::none();
        };
        let today = clock.local().date_naive();
        let cycle_start_day = config.panel_menus.network.reachability.cycle_start_day();
        match self
            .readings
            .metered_volume
            .observe(throughput, clock.instant)
        {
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

    fn to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ReachabilityMessage> {
        NodeAction::Batch(vec![
            self.uplink_state
                .update(UplinkStateMessage::State(message.clone()), config, clock)
                .map(ReachabilityMessage::UplinkState),
            self.download
                .update(message.clone(), config, clock)
                .map(ReachabilityMessage::Download),
            self.upload
                .update(message.clone(), config, clock)
                .map(ReachabilityMessage::Upload),
            self.internet_round_trip
                .update(
                    InternetRoundTripMessage::State(message.clone()),
                    config,
                    clock,
                )
                .map(ReachabilityMessage::InternetRoundTrip),
        ])
    }
}

impl PanelNode for ReachabilityGroup {
    type Message = ReachabilityMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, ReachabilityMessage> {
        match place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(self.headline_view(config, clock, NodePlace::Handle(Default::default())))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => Row::with_children(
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
                        NodePlace::PanelItem,
                        |state| state.effective_pin() == PinState::Pinned,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            NodePlace::Handle(_) => row![
                self.icon_view(config),
                self.headline_view(config, clock, place)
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
    ) -> NodeAction<ReachabilityMessage> {
        match message {
            ReachabilityMessage::Throughput(delivery) => {
                self.readings.throughput.receive(delivery, clock);
                self.tally_metered_volume(config, clock).into()
            }
            ReachabilityMessage::MeteredTotalsLoaded(loaded) => {
                self.readings
                    .metered_volume
                    .totals_loaded(loaded, clock.instant);
                NodeAction::None
            }
            ReachabilityMessage::UplinkState(message) => self
                .uplink_state
                .update(message, config, clock)
                .map(ReachabilityMessage::UplinkState),
            ReachabilityMessage::Download(message) => self
                .download
                .update(message, config, clock)
                .map(ReachabilityMessage::Download),
            ReachabilityMessage::Upload(message) => self
                .upload
                .update(message, config, clock)
                .map(ReachabilityMessage::Upload),
            ReachabilityMessage::InternetRoundTrip(message) => self
                .internet_round_trip
                .update(message, config, clock)
                .map(ReachabilityMessage::InternetRoundTrip),
            ReachabilityMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                self.system_bus.adopt(&message);

                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![restored, self.to_rows(&message, config, clock)])
            }
            ReachabilityMessage::State(message) => {
                self.system_bus.adopt(&message);

                let changed = self.state.update(message);
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.to_rows(&inherit, config, clock)])
            }
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<ReachabilityMessage> {
        Subscription::batch([
            NodeFeed::on_bus::<InterfaceThroughput, _>(
                &self.system_bus,
                |bus, ()| bus,
                ReachabilityMessage::Throughput,
            )
            .subscription(),
            self.uplink_state
                .subscription(config)
                .map(ReachabilityMessage::UplinkState),
            self.internet_round_trip
                .subscription(config)
                .map(ReachabilityMessage::InternetRoundTrip),
        ])
    }
}
