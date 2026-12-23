use std::{collections::BTreeMap, mem::take, path::PathBuf, sync::Arc};

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, Space},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardedNode, DrawPlacement, GroupState, Liveness, NodeAction, NodeStateMessage,
    PanelItem, PanelNode, PinState, RestoredStates,
};
use sottomano_surfaces::{
    background_runtime::{background_work::push_polled_subscription, clock::Clock},
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{
        engaged_looks::glyph_looks, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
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
    engine_containers::{
        EngineContainerMessage, EngineContainerRow, EngineRowRecord, UnreadableUnit,
        elided_rows_view, engine_failure_label, listing_records,
    },
    reconciled_rows::reconciled_rows,
};
use crate::{
    services_menu::ci_runs_group::discovered_systemd_services::{
        DiscoveredSystemdServices, ScopedServiceCommands,
    },
    virtualization_menu::engine_containers::EngineSourceValue,
};

pub struct PodmanEnginesGroup {
    pub services: DiscoveredSystemdServices,
    pub engines: Vec<DiscoveredPodmanEngine>,
    pub readouts: BTreeMap<PathBuf, LatestSourceValue<EngineListingSource>>,
    pub containers: BTreeMap<String, EngineContainerRow>,
    pub restored: RestoredStates,
    pub state: GroupState,
    pub session_bus: BusLink<SessionBus>,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum PodmanEnginesMessage {
    Services(ScopedServiceCommands),
    Engine(
        PathBuf,
        Result<Arc<EngineListing>, <EngineListingSource as Source>::SourceError>,
    ),
    Container(String, EngineContainerMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for PodmanEnginesMessage {
    fn from(message: NodeStateMessage) -> Self {
        PodmanEnginesMessage::State(message)
    }
}

fn podman_glyph() -> IconGlyph {
    IconGlyph::SimpleIcon(SimpleIcon::Podman)
}

impl Default for PodmanEnginesGroup {
    fn default() -> Self {
        Self {
            session_bus: BusLink::Connecting,
            system_bus: BusLink::Connecting,
            services: DiscoveredSystemdServices::default(),
            engines: Vec::new(),
            readouts: BTreeMap::new(),
            containers: BTreeMap::new(),
            restored: RestoredStates::default(),
            state: GroupState::from(IndicatorGroupIdentity::sole(
                IndicatorGroupFamily::PodmanEngines,
            )),
        }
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

    fn engine_records(&self, engine: &DiscoveredPodmanEngine) -> Vec<EngineRowRecord> {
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
                vec![EngineRowRecord::Unreadable {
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

    fn reconcile_containers(&mut self) -> NodeAction<PodmanEnginesMessage> {
        let records: Vec<EngineRowRecord> = self
            .engines
            .iter()
            .flat_map(|engine| self.engine_records(engine))
            .collect();
        self.containers = reconciled_rows(
            take(&mut self.containers),
            records,
            &self.state,
            &self.restored,
            EngineRowRecord::name,
            |kept: EngineContainerRow, record| EngineContainerRow { record, ..kept },
            |record, state| EngineContainerRow { record, state },
        );
        NodeAction::None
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
            self.containers
                .iter()
                .map(|(name, container)| {
                    container.state.menu_item(
                        container
                            .view(
                                config,
                                clock,
                                DrawPlacement::MenuRow(layout),
                                (),
                                &self.state,
                            )
                            .map(move |message| {
                                PodmanEnginesMessage::Container(name.clone(), message)
                            }),
                        &self.state,
                    )
                })
                .collect(),
        )
    }

    fn forward_to_containers(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PodmanEnginesMessage> {
        NodeAction::Batch(
            self.containers
                .iter_mut()
                .map(|(name, container)| {
                    let name = name.clone();
                    container
                        .update(
                            EngineContainerMessage::State(message.clone()),
                            config,
                            clock,
                            &self.state,
                        )
                        .map(move |message| PodmanEnginesMessage::Container(name.clone(), message))
                })
                .collect(),
        )
    }
}

impl PanelNode for PodmanEnginesGroup {
    type Message = PodmanEnginesMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, PodmanEnginesMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, PodmanEnginesMessage> {
            podman_glyph().view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(glyph_looks(
                        podman_glyph(),
                        StatusLook::default(),
                        config.theme.font.icon_size_px,
                    ))
                    .value(Space::new())
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let pinned_group: Vec<Element<'node, _>> = match self.state.pin {
                    PinState::Pinned => {
                        vec![PanelItem::new(icon_view(config)).group_view(&self.state, config)]
                    }
                    PinState::Unpinned => Vec::new(),
                };
                Row::with_children(
                    pinned_group.into_iter().chain(
                        self.containers
                            .iter()
                            .filter(|(_name, row)| {
                                row.state.effective_pin(&self.state) == PinState::Pinned
                            })
                            .map(|(name, row)| {
                                row.view(config, clock, DrawPlacement::PanelItem, (), &self.state)
                                    .map(move |message| {
                                        PodmanEnginesMessage::Container(name.clone(), message)
                                    })
                            }),
                    ),
                )
                .align_y(Alignment::Center)
                .into()
            }
            DrawPlacement::Handle(_) => icon_view(config),
        }
    }

    fn update(
        &mut self,
        message: PodmanEnginesMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<PodmanEnginesMessage> {
        match message {
            PodmanEnginesMessage::Services(scoped_commands) => {
                self.services.receive_pushed(scoped_commands);
                self.adopt_discovered();
                self.reconcile_containers()
            }
            PodmanEnginesMessage::Engine(socket_path, delivery) => {
                self.readouts
                    .entry(socket_path)
                    .or_default()
                    .receive_push_polled(delivery, clock);
                self.reconcile_containers()
            }
            PodmanEnginesMessage::Container(name, message) => {
                let Some(container) = self.containers.get_mut(&name) else {
                    return NodeAction::None;
                };
                container
                    .update(message, config, clock, &self.state)
                    .map(move |message| PodmanEnginesMessage::Container(name.clone(), message))
            }
            PodmanEnginesMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.session_bus.adopt(&message);
                self.system_bus.adopt(&message);

                self.restored.update(&message);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_containers(&message, config, clock),
                ])
            }
            PodmanEnginesMessage::State(message) => {
                self.session_bus.adopt(&message);
                self.system_bus.adopt(&message);

                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_containers(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<PodmanEnginesMessage> {
        let listed = self.state.liveness() != Liveness::Closed
            || self
                .containers
                .values()
                .any(|container| container.state.liveness(&self.state) != Liveness::Closed);
        let engine_feeds = if listed {
            Subscription::batch(self.engines.iter().map(|engine| {
                BusLink::<ScopeBus>::serving_scope(
                    engine.unit.scope,
                    &self.session_bus,
                    &self.system_bus,
                )
                .subscription(|scope_bus| {
                    push_polled_subscription(EngineListingSource {
                        scope_bus,
                        discovered_podman_engine: engine.clone(),
                    })
                    .with(engine.socket_path.clone())
                    .map(|(key, fetch)| PodmanEnginesMessage::Engine(key, fetch))
                })
            }))
        } else {
            Subscription::none()
        };
        Subscription::batch([
            DiscoveredSystemdServices::subscription(&self.session_bus, &self.system_bus)
                .map(PodmanEnginesMessage::Services),
            engine_feeds,
        ])
    }
}

impl PodmanEnginesGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::PodmanEngines.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        self.containers
            .get(&row.to_string())
            .map(|container| container.hover_card(config, clock, (), &self.state))
    }
}
