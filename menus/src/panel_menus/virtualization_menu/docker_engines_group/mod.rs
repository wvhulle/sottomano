use std::marker::PhantomData;

use sottomano_surfaces::indicator_group_identity::{IndicatorGroupIdentity, NodeName};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        glyph_headline::GlyphHeadline,
        indicator_drawing::NodeIcon,
        panel_node::{
            ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode, Refresh, SharedSource,
        },
        snapshot_absence::AwaitingSource,
        source_placeholder::SourcePlaceholder,
    },
    panel_menus::virtualization_menu::{
        engine_containers::{ContainerSwitchRequest, nodes_ending_in_hidden_count},
        switched_container::SwitchedContainer,
    },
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
};

use self::docker_engine_indicators::{ListedContainerIndicator, UnreadableEngineIndicator};
use crate::{
    group_indicators::{
        indicator_group_interaction::IndicatorGroupInteraction, snapshot_absence::AbsenceCause,
        subscribed_snapshot::SubscribedSnapshot,
    },
    panel_menus::{
        menu_routing::PanelMenusMessage,
        virtualization_menu::{
            engine_containers::{
                EngineContainerAddress, EngineContainerInteraction, EngineContainers,
                container_switch_task,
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

fn docker_switched(request: ContainerSwitchRequest) -> IndicatorGroupInteraction {
    IndicatorGroupInteraction::from(VirtualizationMenuInteraction::DockerEngines(
        EngineContainerInteraction::SwitchContainer(request),
    ))
}

impl DockerEnginesGroup {
    fn listed_nodes<'model>(
        engine: &'model DockerEngineSocket,
        listing: &'model DockerEngineListing,
    ) -> Vec<ErasedNode<'model>> {
        listing
            .listings
            .iter()
            .map(|listed| {
                ErasedIndicator(SwitchedContainer {
                    row: ListedContainerIndicator { engine, listed },
                    run_state: listed.run_state,
                    address: EngineContainerAddress {
                        socket_path: Cow::Owned(engine.socket_path.display().to_string()),
                        container_id: Cow::Owned(listed.id.clone()),
                    },
                    switched: docker_switched,
                })
                .into()
            })
            .collect()
    }

    fn engine_nodes<'model>(
        &'model self,
        engine: &'model DockerEngineSocket,
    ) -> Vec<ErasedNode<'model>> {
        match self.readouts.get(&engine.socket_path) {
            Some(SubscribedSnapshot::Available {
                snapshot: DockerEngineReadout { engine_listing },
                ..
            }) => {
                let engine_containers = EngineContainers {
                    socket_path: &engine.socket_path,
                    owner: &engine.owner,
                    listing: engine_listing,
                };
                engine_containers
                    .running_nodes(docker_switched)
                    .into_iter()
                    .chain(engine_containers.stopped_nodes(docker_switched))
                    .collect()
            }
            Some(SubscribedSnapshot::Unavailable {
                cause: AbsenceCause::FetchFailed(read_failure),
            }) => vec![
                ErasedIndicator(UnreadableEngineIndicator {
                    engine,
                    read_failure,
                })
                .into(),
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
                Some(engine_listings) => match engine_listings.get() {
                    Some(listing) => Self::listed_nodes(engine, listing),
                    None => vec![
                        ErasedIndicator(SourcePlaceholder {
                            snapshot: engine_listings,
                            glyph: docker_glyph(),
                            refresh: Refresh::Unrefreshable,
                            source: PhantomData,
                        })
                        .into(),
                    ],
                },
                None => vec![
                    ErasedIndicator(AwaitingSource::<DockerEngineListing> {
                        glyph: docker_glyph(),
                        source: PhantomData,
                    })
                    .into(),
                ],
            },
        }
    }
}

impl<'model> PanelNode<'model> for &'model DockerEnginesGroup {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::DockerEngines.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(docker_glyph())
    }

    fn source(&self, _config: &Config) -> Subscription<PanelMenusMessage> {
        self.listing_sources()
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let docker_engines = *self;
        nodes_ending_in_hidden_count(
            docker_engines
                .engines
                .iter()
                .flat_map(|engine| docker_engines.engine_nodes(engine))
                .collect(),
        )
        .into_iter()
        .chain([SharedSource::listed("DockerEngines rows", move || {
            docker_engines.readout_sources()
        })])
        .collect()
    }
}

impl<'model> IndicatorGroup<'model> for &'model DockerEnginesGroup {
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::DockerEngines)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(IndicatorGroupFamily::DockerEngines.title()),
            status: self.shown_status_look(),
        })
    }
}
