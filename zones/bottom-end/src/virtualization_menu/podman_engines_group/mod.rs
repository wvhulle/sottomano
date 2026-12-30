use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
    path::PathBuf,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue, IndicatorNode,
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
};
use sottomano_system_commands::container_power::ContainerEngineApi;
use sottomano_system_readings::{
    Source,
    podman_container_engine::{
        libpod_running_containers::{EngineListing, EngineListingSource},
        systemd_service_engine_discovery::DiscoveredPodmanEngine,
    },
    system_protocol_clients::dbus_desktop_buses::{ScopeBus, SessionBus, SystemBus},
};
use sottomano_toml_config::Config;

use super::{
    engine_container_indicator::EngineContainerIndicator,
    engine_containers::{
        EngineGuestRecord, EngineSourceValue, UnreadableUnit, engine_failure_label, listing_records,
    },
    guest_power::GuestPowerMessage,
};
use crate::{
    services_menu::discovered_systemd_services::{
        DiscoveredSystemdServices, ScopedServiceCommands,
    },
    virtualization_menu::{VirtualizationMenu, menu_routing::VirtualizationMenuMessage},
};

pub struct PodmanEnginesGroup {
    pub services: DiscoveredSystemdServices,
    pub engines: Vec<DiscoveredPodmanEngine>,
    pub readouts: BTreeMap<PathBuf, LatestSourceValue<EngineListingSource>>,
    pub indicators: BTreeMap<GuestName, Box<dyn IndicatorNode<PodmanEnginesGroup>>>,
    pub state: GroupState,
    pub session_bus: BusLink<SessionBus>,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum PodmanEnginesMessage {
    Services(ScopedServiceCommands),
    Engine(
        PathBuf,
        Result<EngineListing, <EngineListingSource as Source>::SourceError>,
    ),
    Indicator(KeyedChildEvent<GuestName, GuestPowerMessage>),
    State(NodeStateMessage),
}

impl Default for PodmanEnginesGroup {
    fn default() -> Self {
        Self {
            services: DiscoveredSystemdServices::default(),
            engines: Vec::new(),
            readouts: BTreeMap::new(),
            session_bus: BusLink::Connecting,
            system_bus: BusLink::Connecting,
            indicators: BTreeMap::new(),
            state: GroupState::default(),
        }
    }
}

impl From<KeyedChildEvent<GuestName, GuestPowerMessage>> for PodmanEnginesMessage {
    fn from(event: KeyedChildEvent<GuestName, GuestPowerMessage>) -> Self {
        PodmanEnginesMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for PodmanEnginesMessage {
    fn from(message: NodeStateMessage) -> Self {
        PodmanEnginesMessage::State(message)
    }
}

impl Index<GuestName> for PodmanEnginesGroup {
    type Output = dyn IndicatorNode<PodmanEnginesGroup>;

    fn index(&self, key: GuestName) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for PodmanEnginesGroup {
    type ChildKey = GuestName;
    type Child = dyn IndicatorNode<PodmanEnginesGroup>;
    type ChildMessage = GuestPowerMessage;
    type ChildInput<'parent> = ();
    type Message = PodmanEnginesMessage;

    fn child_keys(&self) -> impl Iterator<Item = GuestName> {
        self.indicators.keys().cloned()
    }
}

impl Display for PodmanEnginesGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::PodmanEngines.title())
    }
}

impl PodmanEnginesGroup {
    fn adopt_discovered(&mut self) {
        let mut engines: Vec<DiscoveredPodmanEngine> = self
            .services
            .discovered(DiscoveredPodmanEngine::discovered)
            .collect();
        engines.dedup_by(|later, earlier| later.socket_path == earlier.socket_path);
        self.readouts.retain(|socket_path, _| {
            engines
                .iter()
                .any(|engine| &engine.socket_path == socket_path)
        });
        self.engines = engines;
    }

    fn engine_records(&self, engine: &DiscoveredPodmanEngine) -> Vec<EngineGuestRecord> {
        match self.readouts.get(&engine.socket_path) {
            Some(
                readout_value @ (LatestSourceValue::Current { value, .. }
                | LatestSourceValue::Stale { value, .. }),
            ) => listing_records(
                ContainerEngineApi::Libpod,
                &engine.socket_path,
                &engine.owner,
                value,
                &EngineSourceValue::PodmanListing(readout_value.clone()),
            ),
            Some(readout_value @ LatestSourceValue::Failed(read_failure)) => {
                vec![EngineGuestRecord::Unreadable {
                    source: EngineSourceValue::PodmanListing(readout_value.clone()),
                    socket_path: engine.socket_path.clone(),
                    owner: engine.owner.clone(),
                    unit: UnreadableUnit::Named(engine.unit.unit_name.clone()),
                    failure_label: engine_failure_label(read_failure),
                    failure_text: read_failure.to_string(),
                }]
            }
            Some(
                LatestSourceValue::Awaiting
                | LatestSourceValue::InputsMissing
                | LatestSourceValue::Absent(_),
            )
            | None => Vec::new(),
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

impl GroupNode for PodmanEnginesGroup {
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
        SimpleIcon::Podman.into()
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
            icon: self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &VirtualizationGroupKey,
        message: PodmanEnginesMessage,
        _input: (),
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PodmanEnginesMessage> {
        match message {
            PodmanEnginesMessage::Services(scoped_commands) => {
                self.services.receive(scoped_commands, clock);
                self.adopt_discovered();
                self.reconcile_containers(*group_key);
                NodeAction::None
            }
            PodmanEnginesMessage::Engine(socket_path, delivery) => {
                self.readouts
                    .entry(socket_path)
                    .or_default()
                    .receive(delivery, clock);
                self.reconcile_containers(*group_key);
                NodeAction::None
            }
            PodmanEnginesMessage::Indicator(KeyedChildEvent { key, event }) => {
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
            PodmanEnginesMessage::State(message) => {
                self.session_bus.adopt(&message);
                self.system_bus.adopt(&message);
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(&self, _input: (), _config: &Config) -> Subscription<PodmanEnginesMessage> {
        let engine_feeds = if self
            .liveness_among(self.child_keys(), &self.state)
            .min(self.state.liveness())
            == Liveness::Closed
        {
            Subscription::none()
        } else {
            Subscription::batch(self.engines.iter().map(|engine| {
                BusLink::<ScopeBus>::serving_scope(
                    engine.unit.scope,
                    &self.session_bus,
                    &self.system_bus,
                )
                .subscription(|scope_bus| {
                    source_subscription(EngineListingSource {
                        scope_bus,
                        discovered_podman_engine: engine.clone(),
                    })
                    .with(engine.socket_path.clone())
                    .map(|(key, fetch)| PodmanEnginesMessage::Engine(key, fetch))
                })
            }))
        };
        Subscription::batch([
            DiscoveredSystemdServices::subscription(&self.session_bus, &self.system_bus)
                .map(PodmanEnginesMessage::Services),
            engine_feeds,
        ])
    }
}

impl From<KeyedGroupMessage<VirtualizationGroupKey, PodmanEnginesMessage>>
    for VirtualizationMenuMessage
{
    fn from(keyed: KeyedGroupMessage<VirtualizationGroupKey, PodmanEnginesMessage>) -> Self {
        VirtualizationMenuMessage::PodmanEngines(keyed.message)
    }
}

impl TryFrom<VirtualizationMenuMessage> for PodmanEnginesMessage {
    type Error = VirtualizationMenuMessage;

    fn try_from(message: VirtualizationMenuMessage) -> Result<Self, VirtualizationMenuMessage> {
        match message {
            VirtualizationMenuMessage::PodmanEngines(message) => Ok(message),
            other => Err(other),
        }
    }
}
