use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
    path::PathBuf,
};

use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeStateMessage, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::guest_indicators::GuestName,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_commands::container_power::ContainerEngineApi;
use sottomano_system_readings::{
    Source,
    backing_service_availability::Availability,
    docker_container_engine::{
        DockerEngineListing, DockerEngineListingSource, DockerEngineProbe, DockerEngineProbeSource,
        DockerEngineReadout, DockerEngineReadoutSource, DockerEngineSocket,
        candidate_docker_sockets,
    },
};
use sottomano_toml_config::Config;

use super::{
    engine_container_indicator::EngineContainerIndicator,
    engine_containers::{
        EngineContainer, EngineGuestRecord, EngineSourceValue, UnreadableUnit, elided_rows_view,
        engine_failure_label, listing_records,
    },
    guest_power::GuestPowerMessage,
};

pub struct DockerEnginesGroup {
    pub engines: Vec<DockerEngineSocket>,
    pub probes: BTreeMap<PathBuf, LatestSourceValue<DockerEngineProbeSource>>,
    pub listings: BTreeMap<PathBuf, LatestSourceValue<DockerEngineListingSource>>,
    pub readouts: BTreeMap<PathBuf, LatestSourceValue<DockerEngineReadoutSource>>,
    pub indicators: ChildNodes<DockerEnginesGroup>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum DockerEnginesMessage {
    Probe(
        PathBuf,
        Result<DockerEngineProbe, <DockerEngineProbeSource as Source>::SourceError>,
    ),
    Listing(
        PathBuf,
        Result<DockerEngineListing, <DockerEngineListingSource as Source>::SourceError>,
    ),
    Readout(
        PathBuf,
        Result<DockerEngineReadout, <DockerEngineReadoutSource as Source>::SourceError>,
    ),
    Indicator(KeyedChildEvent<GuestName, GuestPowerMessage>),
    State(NodeStateMessage),
}

impl Default for DockerEnginesGroup {
    fn default() -> Self {
        Self {
            engines: candidate_docker_sockets(),
            probes: BTreeMap::new(),
            listings: BTreeMap::new(),
            readouts: BTreeMap::new(),
            indicators: ChildNodes::default(),
            state: GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::DockerEngines)),
        }
    }
}

impl From<KeyedChildEvent<GuestName, GuestPowerMessage>> for DockerEnginesMessage {
    fn from(event: KeyedChildEvent<GuestName, GuestPowerMessage>) -> Self {
        DockerEnginesMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for DockerEnginesMessage {
    fn from(message: NodeStateMessage) -> Self {
        DockerEnginesMessage::State(message)
    }
}

impl Index<GuestName> for DockerEnginesGroup {
    type Output = dyn IndicatorNode<DockerEnginesGroup>;

    fn index(&self, key: GuestName) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for DockerEnginesGroup {
    type ChildKey = GuestName;
    type Child = dyn IndicatorNode<DockerEnginesGroup>;
    type ChildMessage = GuestPowerMessage;
    type ChildInput<'parent> = ();
    type Message = DockerEnginesMessage;

    fn child_keys(&self) -> impl Iterator<Item = GuestName> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for DockerEnginesGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::DockerEngines.title())
    }
}

impl DockerEnginesGroup {
    fn probe_availability(&self, engine: &DockerEngineSocket) -> Option<Availability> {
        self.probes
            .get(&engine.socket_path)?
            .get()
            .map(|probe| probe.engine_availability)
    }

    fn status_look(&self) -> StatusLook {
        if self
            .engines
            .iter()
            .any(|engine| self.probe_availability(engine) == Some(Availability::Available))
        {
            StatusLook::default()
        } else {
            StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            }
        }
    }

    fn engine_records(&self, engine: &DockerEngineSocket) -> Vec<EngineGuestRecord> {
        let readout = self.readouts.get(&engine.socket_path);
        match readout {
            Some(
                readout_value @ (LatestSourceValue::Current { value, .. }
                | LatestSourceValue::Stale { value, .. }),
            ) => listing_records(
                ContainerEngineApi::Docker,
                &engine.socket_path,
                &engine.owner,
                &value.engine_listing,
                &EngineSourceValue::DockerReadout(readout_value.clone()),
            ),
            Some(readout_value @ LatestSourceValue::Failed(read_failure)) => {
                vec![EngineGuestRecord::Unreadable {
                    source: EngineSourceValue::DockerReadout(readout_value.clone()),
                    socket_path: engine.socket_path.clone(),
                    owner: engine.owner.clone(),
                    unit: UnreadableUnit::Unnamed,
                    failure_label: engine_failure_label(read_failure),
                    failure_text: read_failure.to_string(),
                }]
            }
            Some(LatestSourceValue::Absent(_)) => Vec::new(),
            Some(LatestSourceValue::Awaiting | LatestSourceValue::InputsMissing) | None => {
                match self.listings.get(&engine.socket_path) {
                    _ if self.probe_availability(engine) == Some(Availability::Unavailable) => {
                        Vec::new()
                    }
                    Some(listing_value) => listing_value
                        .get()
                        .into_iter()
                        .flat_map(|listing| listing.listings.iter().cloned())
                        .map(|listed| EngineGuestRecord::Container {
                            engine_api: ContainerEngineApi::Docker,
                            socket_path: engine.socket_path.clone(),
                            owner: engine.owner.clone(),
                            container: EngineContainer::Listed(listed),
                            source: EngineSourceValue::DockerListing(listing_value.clone()),
                        })
                        .collect(),
                    None => Vec::new(),
                }
            }
        }
    }

    fn reconcile_containers(&mut self) {
        let containers = self
            .engines
            .iter()
            .flat_map(|engine| self.engine_records(engine))
            .map(|record| {
                (
                    GuestName::from(record.name()),
                    EngineContainerIndicator::from(record),
                )
            })
            .collect();
        self.indicators.replace_quiet(&self.state, containers);
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, DockerEnginesMessage>> {
        elided_rows_view(
            config,
            layout,
            self.indicators
                .menu_rows((), &self.state, config, clock, layout),
        )
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, DockerEnginesMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: status_glyph(
                    IconGlyph::SimpleIcon(SimpleIcon::Docker),
                    self.status_look(),
                    config.theme.font.icon_size_px,
                ),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            (),
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        self.indicators.named_card(row, (), config, clock)
    }

    pub fn update(
        &mut self,
        message: DockerEnginesMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<DockerEnginesMessage> {
        match message {
            DockerEnginesMessage::Probe(socket_path, delivery) => {
                self.probes
                    .entry(socket_path)
                    .or_default()
                    .receive(delivery, clock);
                self.reconcile_containers();
                NodeAction::None
            }
            DockerEnginesMessage::Listing(socket_path, delivery) => {
                self.listings
                    .entry(socket_path)
                    .or_default()
                    .receive(delivery, clock);
                self.reconcile_containers();
                NodeAction::None
            }
            DockerEnginesMessage::Readout(socket_path, delivery) => {
                self.readouts
                    .entry(socket_path)
                    .or_default()
                    .receive(delivery, clock);
                self.reconcile_containers();
                NodeAction::None
            }
            DockerEnginesMessage::Indicator(KeyedChildEvent { key, event }) => self
                .indicators
                .update(key, event, (), &self.state, config, clock),
            DockerEnginesMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self) -> Subscription<DockerEnginesMessage> {
        let liveness = self.indicators.widest_liveness(&self.state);
        Subscription::batch(self.engines.iter().flat_map(|engine| {
            let socket_path = engine.socket_path.clone();
            [
                source_subscription(DockerEngineProbeSource {
                    socket_path: socket_path.clone(),
                })
                .with(socket_path.clone())
                .map(|(key, fetch)| DockerEnginesMessage::Probe(key, fetch)),
                if liveness == Liveness::Closed {
                    Subscription::none()
                } else {
                    source_subscription(DockerEngineListingSource {
                        socket_path: socket_path.clone(),
                    })
                    .with(socket_path.clone())
                    .map(|(key, fetch)| DockerEnginesMessage::Listing(key, fetch))
                },
                if liveness == Liveness::Open {
                    source_subscription(DockerEngineReadoutSource {
                        socket_path: socket_path.clone(),
                    })
                    .with(socket_path)
                    .map(|(key, fetch)| DockerEnginesMessage::Readout(key, fetch))
                } else {
                    Subscription::none()
                },
            ]
        }))
    }
}
