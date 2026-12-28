use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
    path::PathBuf,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
    IndicatorNode, KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeStateMessage,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::guest_indicators::GuestName,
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
        EngineGuestRecord, EngineSourceValue, UnreadableUnit, elided_rows_view,
        engine_failure_label, listing_records,
    },
    guest_power::GuestPowerMessage,
};
use crate::services_menu::discovered_systemd_services::{
    DiscoveredSystemdServices, ScopedServiceCommands,
};

pub struct PodmanEnginesGroup {
    pub services: DiscoveredSystemdServices,
    pub engines: Vec<DiscoveredPodmanEngine>,
    pub readouts: BTreeMap<PathBuf, LatestSourceValue<EngineListingSource>>,
    pub indicators: ChildNodes<PodmanEnginesGroup>,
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
            indicators: ChildNodes::default(),
            state: GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::PodmanEngines)),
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
        &self.indicators[key]
    }
}

impl PanelNode for PodmanEnginesGroup {
    type ChildKey = GuestName;
    type Child = dyn IndicatorNode<PodmanEnginesGroup>;
    type ChildMessage = GuestPowerMessage;
    type ChildInput<'parent> = ();
    type Message = PodmanEnginesMessage;

    fn child_keys(&self) -> impl Iterator<Item = GuestName> {
        self.indicators.entries.keys().cloned()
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
    ) -> Vec<MenuItem<'node, PodmanEnginesMessage>> {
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
    ) -> Element<'node, PodmanEnginesMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::SimpleIcon(SimpleIcon::Podman)
                    .view(config.theme.font.icon_size_px, text_color),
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
        message: PodmanEnginesMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PodmanEnginesMessage> {
        match message {
            PodmanEnginesMessage::Services(scoped_commands) => {
                self.services.receive(scoped_commands, clock);
                self.adopt_discovered();
                self.reconcile_containers();
                NodeAction::None
            }
            PodmanEnginesMessage::Engine(socket_path, delivery) => {
                self.readouts
                    .entry(socket_path)
                    .or_default()
                    .receive(delivery, clock);
                self.reconcile_containers();
                NodeAction::None
            }
            PodmanEnginesMessage::Indicator(KeyedChildEvent { key, event }) => self
                .indicators
                .update(key, event, (), &self.state, config, clock),
            PodmanEnginesMessage::State(message) => {
                self.session_bus.adopt(&message);
                self.system_bus.adopt(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self) -> Subscription<PodmanEnginesMessage> {
        let engine_feeds = if self.indicators.widest_liveness(&self.state) == Liveness::Closed {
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
