use std::{collections::BTreeMap, mem::take, path::PathBuf, sync::Arc};

use corredo::popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, Space, row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, Liveness, NodeAction, NodeStateMessage, PanelItem,
    PanelNode, PinState, RestoredStates,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{push_polled_subscription, pushed_subscription},
        clock::Clock,
    },
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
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
    engine_containers::{
        EngineContainer, EngineContainerMessage, EngineContainerRow, EngineRowRecord,
        UnreadableUnit, elided_rows_view, engine_failure_label, listing_records,
    },
    reconciled_rows::reconciled_rows,
};
use crate::virtualization_menu::engine_containers::EngineSourceValue;

pub struct DockerEnginesGroup {
    pub engines: Vec<DockerEngineSocket>,
    pub probes: BTreeMap<PathBuf, LatestSourceValue<DockerEngineProbeSource>>,
    pub listings: BTreeMap<PathBuf, LatestSourceValue<DockerEngineListingSource>>,
    pub readouts: BTreeMap<PathBuf, LatestSourceValue<DockerEngineReadoutSource>>,
    pub containers: BTreeMap<String, EngineContainerRow>,
    pub restored: RestoredStates,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum DockerEnginesMessage {
    Probe(
        PathBuf,
        Result<Arc<DockerEngineProbe>, <DockerEngineProbeSource as Source>::SourceError>,
    ),
    Listing(
        PathBuf,
        Result<Arc<DockerEngineListing>, <DockerEngineListingSource as Source>::SourceError>,
    ),
    Readout(
        PathBuf,
        Result<Arc<DockerEngineReadout>, <DockerEngineReadoutSource as Source>::SourceError>,
    ),
    Container(String, EngineContainerMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for DockerEnginesMessage {
    fn from(message: NodeStateMessage) -> Self {
        DockerEnginesMessage::State(message)
    }
}

fn docker_glyph() -> IconGlyph {
    IconGlyph::SimpleIcon(SimpleIcon::Docker)
}

impl Default for DockerEnginesGroup {
    fn default() -> Self {
        Self {
            engines: candidate_docker_sockets(),
            probes: BTreeMap::new(),
            listings: BTreeMap::new(),
            readouts: BTreeMap::new(),
            containers: BTreeMap::new(),
            restored: RestoredStates::default(),
            state: GroupState::from(IndicatorGroupIdentity::sole(
                IndicatorGroupFamily::DockerEngines,
            )),
        }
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

    #[must_use]
    pub fn icon_view<'node>(&self, config: &Config) -> Element<'node, DockerEnginesMessage> {
        status_glyph(
            docker_glyph(),
            self.status_look(),
            config.theme.font.icon_size_px,
        )
    }

    fn engine_records(&self, engine: &DockerEngineSocket) -> Vec<EngineRowRecord> {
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
                vec![EngineRowRecord::Unreadable {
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
                        .map(|listed| EngineRowRecord::Container {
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

    fn reconcile_containers(&mut self) -> NodeAction<DockerEnginesMessage> {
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
    ) -> Vec<MenuItem<'node, DockerEnginesMessage>> {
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
                                DockerEnginesMessage::Container(name.clone(), message)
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
    ) -> NodeAction<DockerEnginesMessage> {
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
                        .map(move |message| DockerEnginesMessage::Container(name.clone(), message))
                })
                .collect(),
        )
    }
}

impl PanelNode for DockerEnginesGroup {
    type Message = DockerEnginesMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, DockerEnginesMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(glyph_looks(
                        docker_glyph(),
                        self.status_look(),
                        config.theme.font.icon_size_px,
                    ))
                    .value(Space::new())
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let pinned_group: Vec<Element<'node, _>> = match self.state.pin {
                    PinState::Pinned => vec![
                        PanelItem::new(
                            row![self.icon_view(config)]
                                .align_y(Alignment::Center)
                                .into(),
                        )
                        .group_view(&self.state, config),
                    ],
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
                                        DockerEnginesMessage::Container(name.clone(), message)
                                    })
                            }),
                    ),
                )
                .align_y(Alignment::Center)
                .into()
            }
            DrawPlacement::Handle(_) => row![self.icon_view(config)]
                .align_y(Alignment::Center)
                .into(),
        }
    }

    fn update(
        &mut self,
        message: DockerEnginesMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<DockerEnginesMessage> {
        match message {
            DockerEnginesMessage::Probe(socket_path, delivery) => {
                self.probes
                    .entry(socket_path)
                    .or_default()
                    .receive_pushed(delivery);
                self.reconcile_containers()
            }
            DockerEnginesMessage::Listing(socket_path, delivery) => {
                self.listings
                    .entry(socket_path)
                    .or_default()
                    .receive_pushed(delivery);
                self.reconcile_containers()
            }
            DockerEnginesMessage::Readout(socket_path, delivery) => {
                self.readouts
                    .entry(socket_path)
                    .or_default()
                    .receive_push_polled(delivery, clock);
                self.reconcile_containers()
            }
            DockerEnginesMessage::Container(name, message) => {
                let Some(container) = self.containers.get_mut(&name) else {
                    return NodeAction::None;
                };
                container
                    .update(message, config, clock, &self.state)
                    .map(move |message| DockerEnginesMessage::Container(name.clone(), message))
            }
            DockerEnginesMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.restored.update(&message);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_containers(&message, config, clock),
                ])
            }
            DockerEnginesMessage::State(message) => {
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
    ) -> Subscription<DockerEnginesMessage> {
        let rows_liveness = || {
            self.containers
                .values()
                .map(|container| container.state.liveness(&self.state))
        };
        let listed = self.state.liveness() != Liveness::Closed
            || rows_liveness().any(|liveness| liveness != Liveness::Closed);
        let detailed = self.state.liveness() == Liveness::Open
            || rows_liveness().any(|liveness| liveness == Liveness::Open);
        Subscription::batch(self.engines.iter().flat_map(|engine| {
            let socket_path = engine.socket_path.clone();
            [
                pushed_subscription(DockerEngineProbeSource {
                    socket_path: socket_path.clone(),
                })
                .with(socket_path.clone())
                .map(|(key, fetch)| DockerEnginesMessage::Probe(key, fetch)),
                if listed {
                    pushed_subscription(DockerEngineListingSource {
                        socket_path: socket_path.clone(),
                    })
                    .with(socket_path.clone())
                    .map(|(key, fetch)| DockerEnginesMessage::Listing(key, fetch))
                } else {
                    Subscription::none()
                },
                if detailed {
                    push_polled_subscription(DockerEngineReadoutSource {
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

impl DockerEnginesGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::DockerEngines.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        self.containers
            .get(&row.to_string())
            .map(|container| container.hover_card(config, clock, (), &self.state))
    }
}
