mod docker_engine_row;
use iced::Element;
use sottomano_surfaces::{
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_toml_config::Config;

use self::docker_engine_row::DockerEngineRow;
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
mod docker_engine_indicators;

use std::{borrow::Cow, collections::BTreeMap, path::PathBuf};

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    indicator_group_identity::IndicatorGroupFamily,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_commands::{
    container_power::ContainerEngineApi, sink_write_errors::GuestPowerError,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    backing_service_availability::Availability,
    docker_container_engine::{
        DockerEngineListing, DockerEngineProbe, DockerEngineReadout, DockerEngineSocket,
        candidate_docker_sockets,
    },
    podman_container_engine::libpod_running_containers::EngineListing,
};

use self::docker_engine_indicators::{ListedContainerIndicator, UnreadableEngineIndicator};
use crate::{
    group_indicators::{
        group_indicator::GroupIndicator,
        indicator_group_interaction::IndicatorGroupInteraction,
        snapshot_absence::{AbsenceCause, awaiting_source_indicator},
        subscribed_snapshot::SubscribedSnapshot,
    },
    panel_menus::{
        menu_routing::PanelMenusMessage,
        virtualization_menu::{
            engine_container_indicators::{
                EngineContainerAddress, EngineContainerInteraction, EngineContainers,
                RunningContainerIndicator, StoppedContainerIndicator, container_switch_task,
                indicators_ending_in_hidden_count, with_container_switch,
            },
            menu_routing::VirtualizationMenuInteraction,
        },
    },
};

pub struct DockerEnginesGroup {
    engines: Vec<DockerEngineSocket>,
    probes: BTreeMap<PathBuf, SubscribedSnapshot<DockerEngineProbe>>,
    listings: BTreeMap<PathBuf, SubscribedSnapshot<DockerEngineListing>>,
    readouts: BTreeMap<PathBuf, SubscribedSnapshot<DockerEngineReadout>>,
}

impl Default for DockerEnginesGroup {
    fn default() -> Self {
        Self::watching(candidate_docker_sockets())
    }
}

#[derive(Debug)]
pub enum DockerEnginesMessage {
    Probe(PathBuf, SnapshotDelivery<DockerEngineProbe>),
    Listing(PathBuf, SnapshotDelivery<DockerEngineListing>),
    Engine(PathBuf, SnapshotDelivery<DockerEngineReadout>),
    PowerChangeRefused(GuestPowerError),
}

pub type DockerEnginesInteraction = EngineContainerInteraction;

impl DockerEnginesGroup {
    #[must_use]
    pub fn watching(engines: Vec<DockerEngineSocket>) -> Self {
        Self {
            engines,
            probes: BTreeMap::new(),
            listings: BTreeMap::new(),
            readouts: BTreeMap::new(),
        }
    }

    pub fn subscription(&self) -> Subscription<DockerEnginesMessage> {
        Subscription::batch(self.engines.iter().map(|engine| {
            snapshot_subscription::<DockerEngineProbe>(engine.socket_path.clone())
                .with(engine.socket_path.clone())
                .map(|(socket_path, delivery)| DockerEnginesMessage::Probe(socket_path, delivery))
        }))
    }

    fn listing_sources(&self) -> Subscription<PanelMenusMessage> {
        Subscription::batch(self.engines.iter().map(|engine| {
            snapshot_subscription::<DockerEngineListing>(engine.socket_path.clone())
                .with(engine.socket_path.clone())
                .map(|(socket_path, delivery)| DockerEnginesMessage::Listing(socket_path, delivery))
        }))
        .map(PanelMenusMessage::from)
    }

    fn readout_sources(&self) -> Subscription<PanelMenusMessage> {
        Subscription::batch(self.engines.iter().map(|engine| {
            snapshot_subscription::<DockerEngineReadout>(engine.socket_path.clone())
                .with(engine.socket_path.clone())
                .map(|(socket_path, delivery)| DockerEnginesMessage::Engine(socket_path, delivery))
        }))
        .map(PanelMenusMessage::from)
    }

    pub fn update(
        &mut self,
        message: DockerEnginesMessage,
        clock: Clock,
    ) -> Task<DockerEnginesMessage> {
        match message {
            DockerEnginesMessage::Probe(socket_path, delivery) => {
                self.probes
                    .entry(socket_path)
                    .or_default()
                    .receive(delivery, clock);
            }
            DockerEnginesMessage::Listing(socket_path, delivery) => {
                self.listings
                    .entry(socket_path)
                    .or_default()
                    .receive(delivery, clock);
            }
            DockerEnginesMessage::Engine(socket_path, delivery) => {
                self.readouts
                    .entry(socket_path)
                    .or_default()
                    .receive(delivery, clock);
            }
            DockerEnginesMessage::PowerChangeRefused(refusal) => {
                tracing::warn!(%refusal, "docker container power change refused");
            }
        }
        Task::none()
    }

    pub fn interact(
        &mut self,
        interaction: DockerEnginesInteraction,
    ) -> Task<DockerEnginesMessage> {
        match interaction {
            EngineContainerInteraction::SwitchContainer(request) => container_switch_task(
                ContainerEngineApi::Docker,
                request,
                DockerEnginesMessage::PowerChangeRefused,
            ),
        }
    }

    fn probe_availability(&self, engine: &DockerEngineSocket) -> Option<Availability> {
        self.probes
            .get(&engine.socket_path)?
            .get()
            .map(|probe| probe.engine_availability)
    }

    fn probe_presence_count(&self) -> Option<usize> {
        self.engines
            .iter()
            .map(|engine| match self.probe_availability(engine) {
                Some(Availability::Available) => Some(1),
                Some(Availability::Unavailable) | None => None,
            })
            .sum()
    }

    fn running_container_indicators<'view>(
        engine: &'view DockerEngineSocket,
        listing: &'view EngineListing,
        engine_readout: &'view SubscribedSnapshot<DockerEngineReadout>,
    ) -> Vec<GroupIndicator<'view>> {
        let engine_containers = EngineContainers {
            socket_path: &engine.socket_path,
            owner: &engine.owner,
            listing,
        };
        engine_containers
            .running_indicators(|request| {
                IndicatorGroupInteraction::from(VirtualizationMenuInteraction::DockerEngines(
                    EngineContainerInteraction::SwitchContainer(request),
                ))
            })
            .into_iter()
            .zip(&listing.running.containers)
            .map(|(row, container)| {
                row.with_hover_card(Box::new(move |clock| {
                    engine_readout.hover_card_with(
                        RunningContainerIndicator {
                            container,
                            owner: &engine.owner,
                        }
                        .hover_card(clock),
                    )
                }))
            })
            .collect()
    }

    fn stopped_container_indicators<'view>(
        engine: &'view DockerEngineSocket,
        listing: &'view EngineListing,
        engine_readout: &'view SubscribedSnapshot<DockerEngineReadout>,
    ) -> Vec<GroupIndicator<'view>> {
        let engine_containers = EngineContainers {
            socket_path: &engine.socket_path,
            owner: &engine.owner,
            listing,
        };
        engine_containers
            .stopped_indicators(|request| {
                IndicatorGroupInteraction::from(VirtualizationMenuInteraction::DockerEngines(
                    EngineContainerInteraction::SwitchContainer(request),
                ))
            })
            .into_iter()
            .zip(&listing.stopped)
            .map(|(row, container)| {
                row.with_hover_card(Box::new(move |_| {
                    engine_readout.hover_card_with(
                        StoppedContainerIndicator {
                            container,
                            owner: &engine.owner,
                        }
                        .hover_card(),
                    )
                }))
            })
            .collect()
    }

    fn listed_indicators<'view>(
        engine: &'view DockerEngineSocket,
        engine_listings: &'view SubscribedSnapshot<DockerEngineListing>,
        listing: &'view DockerEngineListing,
    ) -> Vec<GroupIndicator<'view>> {
        listing
            .listings
            .iter()
            .map(|listed| {
                let target = EngineContainerAddress {
                    socket_path: Cow::Owned(engine.socket_path.display().to_string()),
                    container_id: Cow::Owned(listed.id.clone()),
                };
                with_container_switch(
                    ListedContainerIndicator { engine, listed }.indicator(),
                    listed.run_state,
                    target,
                    |request| {
                        IndicatorGroupInteraction::from(
                            VirtualizationMenuInteraction::DockerEngines(
                                EngineContainerInteraction::SwitchContainer(request),
                            ),
                        )
                    },
                )
                .with_hover_card(Box::new(move |_| {
                    engine_listings
                        .hover_card_with(ListedContainerIndicator { engine, listed }.hover_card())
                }))
            })
            .collect()
    }

    fn indicator_rows(&self) -> Vec<GroupIndicator<'_>> {
        indicators_ending_in_hidden_count(
            self.engines
                .iter()
                .flat_map(|engine| self.engine_indicator_rows(engine))
                .collect(),
        )
    }

    fn engine_indicator_rows<'view>(
        &'view self,
        engine: &'view DockerEngineSocket,
    ) -> Vec<GroupIndicator<'view>> {
        match self.readouts.get(&engine.socket_path) {
            Some(
                engine_readout @ SubscribedSnapshot::Available {
                    snapshot: DockerEngineReadout { engine_listing },
                    ..
                },
            ) => Self::running_container_indicators(engine, engine_listing, engine_readout)
                .into_iter()
                .chain(Self::stopped_container_indicators(
                    engine,
                    engine_listing,
                    engine_readout,
                ))
                .collect(),
            Some(SubscribedSnapshot::Unavailable {
                cause: AbsenceCause::FetchFailed(read_failure),
            }) => vec![
                UnreadableEngineIndicator {
                    engine,
                    read_failure,
                }
                .indicator(),
            ],
            Some(SubscribedSnapshot::Unavailable {
                cause: AbsenceCause::SourceAbsent,
            }) => Vec::new(),
            Some(SubscribedSnapshot::Unavailable {
                cause: AbsenceCause::Awaiting,
            })
            | None => match self.listings.get(&engine.socket_path) {
                _ if self.probe_availability(engine) == Some(Availability::Unavailable) => {
                    Vec::new()
                }
                Some(engine_listings) => engine_listings.indicator_rows(
                    |listing| Self::listed_indicators(engine, engine_listings, listing),
                    docker_glyph(),
                ),
                None => vec![awaiting_source_indicator::<DockerEngineListing>(
                    docker_glyph(),
                )],
            },
        }
    }
}

impl DockerEnginesGroup {
    fn shown_status_look(&self) -> StatusLook {
        let any_engine_present = self
            .probe_presence_count()
            .is_some_and(|presence_count| presence_count > 0);
        if any_engine_present {
            StatusLook::default()
        } else {
            StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            }
        }
    }
}

fn docker_glyph() -> IconGlyph {
    IconGlyph::SimpleIcon(SimpleIcon::Docker)
}

impl DockerEnginesGroup {
    fn group_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.indicator_rows()
    }
}

#[derive(Clone, Copy)]
pub struct DockerEnginesGroupNode<'model> {
    pub docker_engines: &'model DockerEnginesGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> DockerEnginesGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::DockerEngines)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::DockerEngines.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::sole(
            IndicatorGroupFamily::DockerEngines,
            GroupIndicator::glyph_only(IndicatorGroupFamily::DockerEngines.title(), docker_glyph())
                .with_status_look(self.docker_engines.shown_status_look()),
        )
    }
}

impl<'model> PanelNode<'model> for DockerEnginesGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.docker_engines.listing_sources()
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        group
            .docker_engines
            .group_rows()
            .into_iter()
            .map(|indicator| Box::new(DockerEngineRow { group, indicator }) as BoxedNode<'model>)
            .chain([Box::new(SourceNode {
                key: NodeKey::Source {
                    owner: Box::new(self.key()),
                    source: "DockerEngines rows",
                },
                liveness: Liveness::Pinned,
                subscribe: move || group.docker_engines.readout_sources(),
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
