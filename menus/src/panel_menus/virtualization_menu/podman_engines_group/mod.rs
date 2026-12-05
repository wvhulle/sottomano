use std::{collections::BTreeMap, path::PathBuf};

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Section, SectionWidget, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::IndicatorGroupFamily,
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
use sottomano_toml_config::severity::Severity;

use crate::{
    group_indicators::{
        group_indicator::GroupIndicator,
        indicator_drawing::ReadoutLabel,
        indicator_group_content::{
            IndicatorGroupContent, IndicatorGroupExpansion, IndicatorListing,
        },
        indicator_group_interaction::IndicatorGroupInteraction,
        snapshot_absence::{AbsenceCause, awaiting_source_indicator},
        subscribed_snapshot::SubscribedSnapshot,
    },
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
    expansion: IndicatorGroupExpansion,
}

#[derive(Debug)]
pub enum PodmanEnginesMessage {
    Services(ScopedServiceCommands),
    Engine(PathBuf, SnapshotDelivery<EngineListing>),
    PowerChangeRefused(GuestPowerError),
}

pub type PodmanEnginesInteraction = EngineContainerInteraction;

impl PodmanEnginesGroup {
    pub fn collapse(&mut self) {
        self.expansion.collapse();
    }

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
            EngineContainerInteraction::Expansion(expansion_message) => {
                self.expansion.update(expansion_message);
                Task::none()
            }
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

    fn indicator_listing(&self) -> IndicatorListing<'_> {
        self.engines
            .iter()
            .map(|engine| self.engine_indicator_listing(engine))
            .collect::<IndicatorListing<'_>>()
            .with_listed(indicators_ending_in_hidden_count)
    }

    fn engine_indicator_listing<'view>(
        &'view self,
        engine: &'view DiscoveredPodmanEngine,
    ) -> IndicatorListing<'view> {
        match self.readouts.get(&engine.socket_path) {
            Some(sample @ SubscribedSnapshot::Available { snapshot, .. }) => {
                IndicatorListing::Listed(
                    Self::running_container_indicators(engine, snapshot, sample)
                        .into_iter()
                        .chain(Self::stopped_container_indicators(engine, snapshot, sample))
                        .collect(),
                )
            }
            Some(SubscribedSnapshot::Unavailable {
                cause: AbsenceCause::FetchFailed(read_failure),
            }) => IndicatorListing::Incomplete {
                listed_indicators: Vec::new(),
                unread_sources: vec![
                    UnreadableEngineIndicator {
                        engine,
                        read_failure,
                    }
                    .indicator(),
                ],
            },
            Some(SubscribedSnapshot::Unavailable {
                cause: AbsenceCause::SourceAbsent,
            }) => IndicatorListing::Listed(Vec::new()),
            Some(SubscribedSnapshot::Unavailable {
                cause: AbsenceCause::Awaiting,
            })
            | None => IndicatorListing::Incomplete {
                listed_indicators: Vec::new(),
                unread_sources: vec![awaiting_source_indicator::<EngineListing>(podman_glyph())],
            },
        }
    }

    #[must_use]
    pub fn group_content(&self) -> IndicatorGroupContent<'_> {
        IndicatorGroupContent::expandable(
            IndicatorGroupFamily::PodmanEngines,
            GroupIndicator::glyph_only(IndicatorGroupFamily::PodmanEngines.title(), podman_glyph()),
            &self.expansion,
            |expansion| {
                IndicatorGroupInteraction::from(VirtualizationMenuInteraction::PodmanEngines(
                    EngineContainerInteraction::Expansion(expansion),
                ))
            },
            move || self.indicator_listing(),
        )
    }
}

fn podman_glyph() -> IconGlyph {
    IconGlyph::SimpleIcon(SimpleIcon::Podman)
}
