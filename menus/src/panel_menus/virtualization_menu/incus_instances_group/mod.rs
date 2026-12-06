mod incus_instance_row;
use iced::Element;
use sottomano_surfaces::{
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_toml_config::Config;

use self::incus_instance_row::IncusInstanceRow;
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
    instance_power_switch,
};
use crate::{
    group_indicators::{
        group_indicator::GroupIndicator,
        snapshot_absence::{AbsenceCause, awaiting_source_indicator},
        subscribed_snapshot::SubscribedSnapshot,
    },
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

    fn daemon_indicator_rows(&self, instance_daemon: InstanceDaemon) -> Vec<GroupIndicator<'_>> {
        if let Some(detail_indicator) = self.details.get(&instance_daemon)
            && let Some(instances) = detail_indicator.get()
        {
            return instances
                .details
                .iter()
                .map(|instance| {
                    let row = IncusInstanceIndicator {
                        instance_daemon,
                        instance,
                    }
                    .indicator();
                    instance_power_switch(row, instance_daemon, &instance.listing).with_hover_card(
                        Box::new(move |_| {
                            detail_indicator.hover_card_with(
                                IncusInstanceIndicator {
                                    instance_daemon,
                                    instance,
                                }
                                .hover_card(),
                            )
                        }),
                    )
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
                UnreadableDaemonIndicator {
                    instance_daemon,
                    read_failure,
                }
                .indicator(),
            ],
            Some(listing_indicator) => listing_indicator.indicator_rows(
                |listings| {
                    listings
                        .listings
                        .iter()
                        .map(|listing| {
                            let row = IncusInstanceListingIndicator {
                                instance_daemon,
                                listing,
                            }
                            .indicator();
                            instance_power_switch(row, instance_daemon, listing).with_hover_card(
                                Box::new(move |_| {
                                    listing_indicator.hover_card_with(
                                        IncusInstanceListingIndicator {
                                            instance_daemon,
                                            listing,
                                        }
                                        .hover_card(),
                                    )
                                }),
                            )
                        })
                        .collect()
                },
                incus_glyph(),
            ),
            None => vec![awaiting_source_indicator::<
                FamilyListings<DaemonInstanceListing>,
            >(incus_glyph())],
        }
    }
}

fn incus_glyph() -> IconGlyph {
    Phosphor::CubeFocus(Weight::Regular).into()
}

impl IncusInstancesGroup {
    fn group_rows(&self) -> Vec<GroupIndicator<'_>> {
        WATCHED_DAEMONS
            .into_iter()
            .flat_map(|instance_daemon| self.daemon_indicator_rows(instance_daemon))
            .collect()
    }
}

#[derive(Clone, Copy)]
pub struct IncusInstancesGroupNode<'model> {
    pub incus_instances: &'model IncusInstancesGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> IncusInstancesGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::IncusInstances)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::IncusInstances.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::sole(
            IndicatorGroupFamily::IncusInstances,
            GroupIndicator::glyph_only(IndicatorGroupFamily::IncusInstances.title(), incus_glyph())
                .with_status_look(
                    if WATCHED_DAEMONS.into_iter().any(|instance_daemon| {
                        self.incus_instances.probe_availability(instance_daemon)
                            == Some(Availability::Available)
                    }) {
                        StatusLook::default()
                    } else {
                        StatusLook {
                            activity: Activity::Off,
                            ..StatusLook::default()
                        }
                    },
                ),
        )
    }
}

impl<'model> PanelNode<'model> for IncusInstancesGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        IncusInstancesGroup::listing_sources()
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
            .incus_instances
            .group_rows()
            .into_iter()
            .map(|indicator| Box::new(IncusInstanceRow { group, indicator }) as BoxedNode<'model>)
            .chain([Box::new(SourceNode {
                key: NodeKey::Source {
                    owner: Box::new(self.key()),
                    source: "IncusInstances rows",
                },
                liveness: Liveness::Pinned,
                subscribe: move || IncusInstancesGroup::detail_sources(),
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
