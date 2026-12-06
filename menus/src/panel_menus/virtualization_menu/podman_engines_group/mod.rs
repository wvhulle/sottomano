use std::{borrow::Cow, collections::BTreeMap, marker::PhantomData, path::PathBuf};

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
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::status_look::{Activity, StatusLook},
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

use crate::{
    group_indicators::{
        glyph_headline::GlyphHeadline,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{ErasedIndicator, ErasedNode, Held, Indicator, IndicatorGroup, PanelNode},
        snapshot_absence::{AbsenceCause, AwaitingSource},
        subscribed_snapshot::SubscribedSnapshot,
    },
    panel_menus::{
        menu_routing::PanelMenusMessage,
        services_menu::ci_runs_group::discovered_systemd_services::{
            DiscoveredSystemdServices, ScopedServiceCommands,
        },
        virtualization_menu::{
            engine_containers::{
                EngineContainerInteraction, EngineContainers, container_switch_task,
                engine_failure_label, nodes_ending_in_hidden_count,
            },
            menu_routing::VirtualizationMenuInteraction,
        },
    },
};

struct UnreadableEngineIndicator<'view> {
    engine: &'view DiscoveredPodmanEngine,
    read_failure: &'view EngineReadError,
}

impl UnreadableEngineIndicator<'_> {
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
}

fn podman_glyph() -> IconGlyph {
    IconGlyph::SimpleIcon(SimpleIcon::Podman)
}

impl<'model> PanelNode<'model> for UnreadableEngineIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::from(self.engine.owner.to_string()))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::Cube(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn status(&self) -> StatusLook {
        StatusLook {
            severity: Severity::Critical,
            activity: Activity::Off,
        }
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for UnreadableEngineIndicator<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let label = ReadoutLabel::Labeled(engine_failure_label(self.read_failure).to_owned());
        IndicatorReadout {
            label,
            ..IndicatorReadout::default()
        }
    }
}

impl PodmanEnginesGroup {
    fn engine_nodes<'model>(
        &'model self,
        engine: &'model DiscoveredPodmanEngine,
    ) -> Vec<ErasedNode<'model>> {
        let switched = |request| {
            IndicatorGroupInteraction::from(VirtualizationMenuInteraction::PodmanEngines(
                EngineContainerInteraction::SwitchContainer(request),
            ))
        };
        match self.readouts.get(&engine.socket_path) {
            Some(SubscribedSnapshot::Available { snapshot, .. }) => {
                let engine_containers = EngineContainers {
                    socket_path: &engine.socket_path,
                    owner: &engine.owner,
                    listing: snapshot,
                };
                engine_containers
                    .running_nodes(switched)
                    .into_iter()
                    .chain(engine_containers.stopped_nodes(switched))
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
            | None => vec![
                ErasedIndicator(AwaitingSource::<EngineListing> {
                    glyph: podman_glyph(),
                    source: PhantomData,
                })
                .into(),
            ],
        }
    }
}

impl<'model> PanelNode<'model> for &'model PodmanEnginesGroup {
    type Message = PodmanEnginesMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::PodmanEngines.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(podman_glyph())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let podman_engines = *self;
        nodes_ending_in_hidden_count(
            podman_engines
                .engines
                .iter()
                .flat_map(|engine| podman_engines.engine_nodes(engine))
                .collect(),
        )
    }
}

impl<'model> IndicatorGroup<'model> for &'model PodmanEnginesGroup {
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::PodmanEngines)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(IndicatorGroupFamily::PodmanEngines.title()),
            status: StatusLook::default(),
        })
    }
}
