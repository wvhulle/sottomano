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
        pressed_row::PressedRow,
        snapshot_absence::AwaitingSource,
        source_placeholder::SourcePlaceholder,
    },
    panel_menus::virtualization_menu::incus_instances_group::incus_instance_indicators::instance_power_press,
};

mod incus_instance_indicators;

use std::collections::BTreeMap;

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_identity::IndicatorGroupFamily,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_commands::{
    incus_instances::change_instance_state, sink_write_errors::GuestPowerError,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    backing_service_availability::Availability,
    container_family_snapshots::{FamilyDetails, FamilyListings},
    container_run_state::RunChange,
    incus_instances::{DaemonInstance, DaemonInstanceListing, InstanceDaemon, InstanceDaemonProbe},
};

use self::incus_instance_indicators::{
    IncusInstanceIndicator, IncusInstanceListingIndicator, UnreadableDaemonIndicator,
};
use crate::{
    group_indicators::{snapshot_absence::AbsenceCause, subscribed_snapshot::SubscribedSnapshot},
    panel_menus::menu_routing::PanelMenusMessage,
};

const WATCHED_DAEMONS: [InstanceDaemon; 2] = [InstanceDaemon::Incus, InstanceDaemon::Lxd];

#[derive(Default)]
pub struct IncusInstancesGroup {
    probes: BTreeMap<InstanceDaemon, SubscribedSnapshot<InstanceDaemonProbe>>,
    listings: BTreeMap<InstanceDaemon, SubscribedSnapshot<FamilyListings<DaemonInstanceListing>>>,
    details: BTreeMap<InstanceDaemon, SubscribedSnapshot<FamilyDetails<DaemonInstance>>>,
}

#[derive(Debug)]
pub enum IncusInstancesMessage {
    Probe(InstanceDaemon, SnapshotDelivery<InstanceDaemonProbe>),
    Listings(
        InstanceDaemon,
        SnapshotDelivery<FamilyListings<DaemonInstanceListing>>,
    ),
    Instances(
        InstanceDaemon,
        SnapshotDelivery<FamilyDetails<DaemonInstance>>,
    ),
    StateChangeRefused(GuestPowerError),
}

#[derive(Debug, Clone)]
pub enum IncusInstancesInteraction {
    ChangeState {
        instance_daemon: InstanceDaemon,
        project_name: String,
        instance_name: String,
        run_change: RunChange,
    },
}

impl IncusInstancesGroup {
    pub fn subscription(&self) -> Subscription<IncusInstancesMessage> {
        Subscription::batch(WATCHED_DAEMONS.into_iter().map(|instance_daemon| {
            snapshot_subscription::<InstanceDaemonProbe>(instance_daemon)
                .with(instance_daemon)
                .map(|(instance_daemon, delivery)| {
                    IncusInstancesMessage::Probe(instance_daemon, delivery)
                })
        }))
    }

    fn listing_sources() -> Subscription<PanelMenusMessage> {
        Subscription::batch(WATCHED_DAEMONS.into_iter().map(|instance_daemon| {
            snapshot_subscription::<FamilyListings<DaemonInstanceListing>>(instance_daemon)
                .with(instance_daemon)
                .map(|(instance_daemon, delivery)| {
                    IncusInstancesMessage::Listings(instance_daemon, delivery)
                })
        }))
        .map(PanelMenusMessage::from)
    }

    fn detail_sources() -> Subscription<PanelMenusMessage> {
        Subscription::batch(WATCHED_DAEMONS.into_iter().map(|instance_daemon| {
            snapshot_subscription::<FamilyDetails<DaemonInstance>>(instance_daemon)
                .with(instance_daemon)
                .map(|(instance_daemon, delivery)| {
                    IncusInstancesMessage::Instances(instance_daemon, delivery)
                })
        }))
        .map(PanelMenusMessage::from)
    }

    pub fn update(
        &mut self,
        message: IncusInstancesMessage,
        clock: Clock,
    ) -> Task<IncusInstancesMessage> {
        match message {
            IncusInstancesMessage::Probe(instance_daemon, delivery) => {
                self.probes
                    .entry(instance_daemon)
                    .or_default()
                    .receive(delivery, clock);
                Task::none()
            }
            IncusInstancesMessage::Listings(instance_daemon, delivery) => {
                self.listings
                    .entry(instance_daemon)
                    .or_default()
                    .receive(delivery, clock);
                Task::none()
            }
            IncusInstancesMessage::Instances(instance_daemon, delivery) => {
                self.details
                    .entry(instance_daemon)
                    .or_default()
                    .receive(delivery, clock);
                Task::none()
            }
            IncusInstancesMessage::StateChangeRefused(refusal) => {
                tracing::warn!("incus instance state: {refusal}");
                Task::none()
            }
        }
    }

    pub fn interact(
        &mut self,
        interaction: IncusInstancesInteraction,
    ) -> Task<IncusInstancesMessage> {
        match interaction {
            IncusInstancesInteraction::ChangeState {
                instance_daemon,
                project_name,
                instance_name,
                run_change,
            } => Task::future(async move {
                change_instance_state(instance_daemon, &project_name, &instance_name, run_change)
                    .await
                    .err()
            })
            .and_then(|refusal| Task::done(IncusInstancesMessage::StateChangeRefused(refusal))),
        }
    }

    fn probe_availability(&self, instance_daemon: InstanceDaemon) -> Option<Availability> {
        self.probes.get(&instance_daemon)?.get().map(
            |InstanceDaemonProbe {
                 daemon_availability: availability,
             }| *availability,
        )
    }
}

fn incus_glyph() -> IconGlyph {
    Phosphor::CubeFocus(Weight::Regular).into()
}

impl IncusInstancesGroup {
    fn daemon_nodes(&self, instance_daemon: InstanceDaemon) -> Vec<ErasedNode<'_>> {
        if let Some(instances) = self
            .details
            .get(&instance_daemon)
            .and_then(SubscribedSnapshot::get)
        {
            return instances
                .details
                .iter()
                .map(|instance| {
                    ErasedIndicator(PressedRow {
                        row: IncusInstanceIndicator {
                            instance_daemon,
                            instance,
                        },
                        left_click: instance_power_press(instance_daemon, &instance.listing),
                    })
                    .into()
                })
                .collect();
        }
        if self.probe_availability(instance_daemon) == Some(Availability::Unavailable) {
            return Vec::new();
        }
        match self.listings.get(&instance_daemon) {
            Some(SubscribedSnapshot::Unavailable {
                cause: AbsenceCause::FetchFailed(read_failure),
            }) => vec![
                ErasedIndicator(UnreadableDaemonIndicator {
                    instance_daemon,
                    read_failure,
                })
                .into(),
            ],
            Some(listing_snapshot) => match listing_snapshot.get() {
                Some(listings) => listings
                    .listings
                    .iter()
                    .map(|listing| {
                        ErasedIndicator(PressedRow {
                            row: IncusInstanceListingIndicator {
                                instance_daemon,
                                listing,
                            },
                            left_click: instance_power_press(instance_daemon, listing),
                        })
                        .into()
                    })
                    .collect(),
                None => vec![
                    ErasedIndicator(SourcePlaceholder {
                        snapshot: listing_snapshot,
                        glyph: incus_glyph(),
                        refresh: Refresh::Unrefreshable,
                        source: PhantomData,
                    })
                    .into(),
                ],
            },
            None => vec![
                ErasedIndicator(AwaitingSource::<FamilyListings<DaemonInstanceListing>> {
                    glyph: incus_glyph(),
                    source: PhantomData,
                })
                .into(),
            ],
        }
    }
}

impl<'model> PanelNode<'model> for &'model IncusInstancesGroup {
    type Message = PanelMenusMessage;
    type Interaction = IncusInstancesInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::IncusInstances.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(incus_glyph())
    }

    fn source(&self, _config: &Config) -> Subscription<PanelMenusMessage> {
        IncusInstancesGroup::listing_sources()
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let incus_instances = *self;
        WATCHED_DAEMONS
            .into_iter()
            .flat_map(|instance_daemon| incus_instances.daemon_nodes(instance_daemon))
            .chain([SharedSource::listed(
                "IncusInstances rows",
                IncusInstancesGroup::detail_sources,
            )])
            .collect()
    }
}

impl<'model> IndicatorGroup<'model> for &'model IncusInstancesGroup {
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::IncusInstances)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        let any_available = WATCHED_DAEMONS.into_iter().any(|instance_daemon| {
            self.probe_availability(instance_daemon) == Some(Availability::Available)
        });
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(IndicatorGroupFamily::IncusInstances.title()),
            status: if any_available {
                StatusLook::default()
            } else {
                StatusLook {
                    activity: Activity::Off,
                    ..StatusLook::default()
                }
            },
        })
    }
}
