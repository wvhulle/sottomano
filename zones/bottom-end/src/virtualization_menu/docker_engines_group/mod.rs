use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
    path::PathBuf,
};

use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, KeyedGroupMessage, ListedIndicator, Liveness, NodeAction, NodeGestures,
    NodeStateMessage, group_state_changed, panel_node::PanelNode, replace_indicators,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::guest_indicators::GuestName,
    menu_handles::menu_group_keys::VirtualizationGroupKey,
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
        EngineContainer, EngineGuestRecord, EngineSourceValue, UnreadableUnit,
        engine_failure_label, listing_records,
    },
    guest_power::GuestPowerMessage,
};
use crate::virtualization_menu::{VirtualizationMenu, menu_routing::VirtualizationMenuMessage};

pub struct DockerEnginesGroup {
    pub engines: Vec<DockerEngineSocket>,
    pub probes: BTreeMap<PathBuf, LatestSourceValue<DockerEngineProbeSource>>,
    pub listings: BTreeMap<PathBuf, LatestSourceValue<DockerEngineListingSource>>,
    pub readouts: BTreeMap<PathBuf, LatestSourceValue<DockerEngineReadoutSource>>,
    pub indicators: BTreeMap<GuestName, Box<dyn IndicatorNode<DockerEnginesGroup>>>,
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
            indicators: BTreeMap::new(),
            state: GroupState::default(),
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for DockerEnginesGroup {
    type ChildKey = GuestName;
    type Child = dyn IndicatorNode<DockerEnginesGroup>;
    type ChildMessage = GuestPowerMessage;
    type ChildInput<'parent> = ();
    type Message = DockerEnginesMessage;

    fn child_keys(&self) -> impl Iterator<Item = GuestName> {
        self.indicators.keys().cloned()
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

    fn reconcile_containers(&mut self, group_key: VirtualizationGroupKey) {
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
        replace_indicators(&mut self.indicators, containers, &group_key, &self.state);
    }
}

impl GroupNode for DockerEnginesGroup {
    type Parent = VirtualizationMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![
            ListedIndicator::discovered(
                EngineContainerIndicator::discovered_glyph(),
                "Each container",
                EngineContainerIndicator::listed_sections(),
            )
            .pressed(&EngineContainerIndicator::listed_presses()),
        ]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input(&self, (): ()) {}

    fn node_glyph(&self) -> IconGlyph {
        SimpleIcon::Docker.into()
    }

    fn headline<'node>(
        &'node self,
        _input: (),
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: status_glyph(
                self.node_glyph(),
                self.status_look(),
                config.theme.font.icon_size_px,
            ),
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &VirtualizationGroupKey,
        message: DockerEnginesMessage,
        _input: (),
        config: &Config,
        clock: Clock,
    ) -> NodeAction<DockerEnginesMessage> {
        match message {
            DockerEnginesMessage::Probe(socket_path, delivery) => {
                self.probes
                    .entry(socket_path)
                    .or_default()
                    .receive(delivery, clock);
                self.reconcile_containers(*group_key);
                NodeAction::None
            }
            DockerEnginesMessage::Listing(socket_path, delivery) => {
                self.listings
                    .entry(socket_path)
                    .or_default()
                    .receive(delivery, clock);
                self.reconcile_containers(*group_key);
                NodeAction::None
            }
            DockerEnginesMessage::Readout(socket_path, delivery) => {
                self.readouts
                    .entry(socket_path)
                    .or_default()
                    .receive(delivery, clock);
                self.reconcile_containers(*group_key);
                NodeAction::None
            }
            DockerEnginesMessage::Indicator(KeyedChildEvent { key, event }) => {
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    (),
                    group_key,
                    &self.state,
                    config,
                    clock,
                )
            }
            DockerEnginesMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(&self, _input: (), _config: &Config) -> Subscription<DockerEnginesMessage> {
        let liveness = self
            .liveness_among(self.child_keys(), &self.state)
            .min(self.state.liveness());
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

impl From<KeyedGroupMessage<VirtualizationGroupKey, DockerEnginesMessage>>
    for VirtualizationMenuMessage
{
    fn from(keyed: KeyedGroupMessage<VirtualizationGroupKey, DockerEnginesMessage>) -> Self {
        VirtualizationMenuMessage::DockerEngines(keyed.message)
    }
}

impl TryFrom<VirtualizationMenuMessage> for DockerEnginesMessage {
    type Error = VirtualizationMenuMessage;

    fn try_from(message: VirtualizationMenuMessage) -> Result<Self, VirtualizationMenuMessage> {
        match message {
            VirtualizationMenuMessage::DockerEngines(message) => Ok(message),
            other => Err(other),
        }
    }
}
