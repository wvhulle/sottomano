mod podman_engine_row;
use std::{collections::BTreeMap, path::PathBuf};

use iced::{Element, Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{
            Section, SectionWidget, dictionary_table, hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle},
    shell_theme::status_look::Activity,
};
use sottomano_system_commands::{
    container_power::ContainerEngineApi, sink_write_errors::GuestPowerError,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    podman_container_engine::{
        libpod_running_containers::{EngineListing, EngineReadError},
        systemd_service_engine_discovery::DiscoveredPodmanEngine,
    },
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
};
use sottomano_toml_config::{Config, severity::Severity};

use self::podman_engine_row::PodmanEngineRow;
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::ReadoutLabel,
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
        },
        snapshot_absence::{AbsenceCause, awaiting_source_indicator},
        subscribed_snapshot::SubscribedSnapshot,
    },
    group_menus::group_menu_state::GroupMenuState,
    panel_menus::{
        services_menu::ci_runs_group::discovered_systemd_services::{
            DiscoveredSystemdServices, ScopedServiceCommands,
        },
        virtualization_menu::{
            engine_container_indicators::{
                EngineContainerInteraction, EngineContainers, RunningContainerIndicator,
                StoppedContainerIndicator, container_switch_task, engine_failure_label,
                indicators_ending_in_hidden_count,
            },
            menu_routing::VirtualizationMenuInteraction,
        },
    },
};

struct UnreadableEngineIndicator<'view> {
    engine: &'view DiscoveredPodmanEngine,
    read_failure: &'view EngineReadError,
}

impl<'view> UnreadableEngineIndicator<'view> {
    fn hover_card(&self) -> Vec<Section> {
        vec![
            Section::new(
                "Error",
                SectionWidget::paragraph(self.read_failure.to_string()),
            ),
            Section::new(
                "Engine",
                dictionary_table([
                    LabeledValue::new("Unit", self.engine.unit.unit_name.clone()),
                    LabeledValue::new("Socket", self.engine.socket_path.display().to_string()),
                ]),
            ),
        ]
    }

    fn indicator(self) -> GroupIndicator<'view> {
        let label = ReadoutLabel::Labeled(engine_failure_label(self.read_failure).to_owned());
        let base = GroupIndicator::glyph_only(
            self.engine.owner.to_string(),
            Phosphor::Cube(Weight::Regular).into(),
        )
        .with_activity(Activity::Off)
        .with_severity(Severity::Critical)
        .with_hover_card(Box::new(move |_| self.hover_card()));
        base.with_label(label)
    }
}

#[derive(Default)]
pub struct PodmanEnginesGroup {
    services: DiscoveredSystemdServices,
    engines: Vec<DiscoveredPodmanEngine>,
    readouts: BTreeMap<PathBuf, SubscribedSnapshot<EngineListing>>,
}

#[derive(Debug)]
pub enum PodmanEnginesMessage {
    Services(ScopedServiceCommands),
    Engine(PathBuf, SnapshotDelivery<EngineListing>),
    PowerChangeRefused(GuestPowerError),
}

pub type PodmanEnginesInteraction = EngineContainerInteraction;

impl PodmanEnginesGroup {
    pub fn subscription(&self, buses: &DesktopBuses) -> Subscription<PodmanEnginesMessage> {
        Subscription::batch(
            [DiscoveredSystemdServices::subscription(buses).map(PodmanEnginesMessage::Services)]
                .into_iter()
                .chain(self.engines.iter().map(|engine| {
                    snapshot_subscription::<EngineListing>(engine.socket_path.clone())
                        .with(engine.socket_path.clone())
                        .map(|(socket_path, delivery)| {
                            PodmanEnginesMessage::Engine(socket_path, delivery)
                        })
                })),
        )
    }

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

    pub fn update(
        &mut self,
        message: PodmanEnginesMessage,
        clock: Clock,
    ) -> Task<PodmanEnginesMessage> {
        match message {
            PodmanEnginesMessage::Services(scoped_commands) => {
                self.services.receive(scoped_commands, clock);
                self.adopt_discovered();
            }
            PodmanEnginesMessage::Engine(socket_path, delivery) => {
                self.readouts
                    .entry(socket_path)
                    .or_default()
                    .receive(delivery, clock);
            }
            PodmanEnginesMessage::PowerChangeRefused(refusal) => {
                tracing::warn!(%refusal, "podman container power change refused");
            }
        }
        Task::none()
    }

    pub fn interact(
        &mut self,
        interaction: PodmanEnginesInteraction,
    ) -> Task<PodmanEnginesMessage> {
        match interaction {
            EngineContainerInteraction::SwitchContainer(request) => container_switch_task(
                ContainerEngineApi::Libpod,
                request,
                PodmanEnginesMessage::PowerChangeRefused,
            ),
        }
    }

    fn running_container_indicators<'view>(
        engine: &'view DiscoveredPodmanEngine,
        listing: &'view EngineListing,
        sample: &'view SubscribedSnapshot<EngineListing>,
    ) -> Vec<GroupIndicator<'view>> {
        let engine_containers = EngineContainers {
            socket_path: &engine.socket_path,
            owner: &engine.owner,
            listing,
        };
        engine_containers
            .running_indicators(|request| {
                IndicatorGroupInteraction::from(VirtualizationMenuInteraction::PodmanEngines(
                    EngineContainerInteraction::SwitchContainer(request),
                ))
            })
            .into_iter()
            .zip(&listing.running.containers)
            .map(|(row, container)| {
                row.with_hover_card(Box::new(move |clock| {
                    sample.hover_card_with(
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
        engine: &'view DiscoveredPodmanEngine,
        listing: &'view EngineListing,
        sample: &'view SubscribedSnapshot<EngineListing>,
    ) -> Vec<GroupIndicator<'view>> {
        let engine_containers = EngineContainers {
            socket_path: &engine.socket_path,
            owner: &engine.owner,
            listing,
        };
        engine_containers
            .stopped_indicators(|request| {
                IndicatorGroupInteraction::from(VirtualizationMenuInteraction::PodmanEngines(
                    EngineContainerInteraction::SwitchContainer(request),
                ))
            })
            .into_iter()
            .zip(&listing.stopped)
            .map(|(row, container)| {
                row.with_hover_card(Box::new(move |_| {
                    sample.hover_card_with(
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
        engine: &'view DiscoveredPodmanEngine,
    ) -> Vec<GroupIndicator<'view>> {
        match self.readouts.get(&engine.socket_path) {
            Some(sample @ SubscribedSnapshot::Available { snapshot, .. }) => {
                Self::running_container_indicators(engine, snapshot, sample)
                    .into_iter()
                    .chain(Self::stopped_container_indicators(engine, snapshot, sample))
                    .collect()
            }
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
            | None => vec![awaiting_source_indicator::<EngineListing>(podman_glyph())],
        }
    }
}

fn podman_glyph() -> IconGlyph {
    IconGlyph::SimpleIcon(SimpleIcon::Podman)
}

impl PodmanEnginesGroup {
    fn group_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.indicator_rows()
    }
}

#[derive(Clone, Copy)]
pub struct PodmanEnginesGroupNode<'model> {
    pub podman_engines: &'model PodmanEnginesGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> PodmanEnginesGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::PodmanEngines)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::PodmanEngines.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::sole(
            IndicatorGroupFamily::PodmanEngines,
            GroupIndicator::glyph_only(IndicatorGroupFamily::PodmanEngines.title(), podman_glyph()),
        )
    }
}

impl<'model> PanelNode<'model> for PodmanEnginesGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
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
            .podman_engines
            .group_rows()
            .into_iter()
            .map(|indicator| Box::new(PodmanEngineRow { group, indicator }) as BoxedNode<'model>)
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
