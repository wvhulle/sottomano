use std::sync::Arc;

use sottomano_panel_nodes::group_indicators::node_tree::CardedNode;
use sottomano_surfaces::{
    background_runtime::background_work::{polled_subscription, pushed_subscription},
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
};
use sottomano_system_readings::Source;

mod incus_instance_row;

use std::{collections::BTreeMap, mem::take};

use corredo::popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, Space},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    DrawPlacement, GroupState, Liveness, NodeAction, NodeStateMessage, PanelItem, PanelNode,
    PinState, RestoredStates,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    backing_service_availability::Availability,
    container_family_snapshots::{FamilyDetails, FamilyListings},
    incus_instances::{DaemonInstance, DaemonInstanceListing, InstanceDaemon, InstanceDaemonProbe},
};
use sottomano_toml_config::Config;

pub use self::incus_instance_row::{IncusInstanceMessage, IncusInstanceRow, IncusRecord};
use super::{engine_containers::engine_failure_label, reconciled_rows::reconciled_rows};

const WATCHED_DAEMONS: [InstanceDaemon; 2] = [InstanceDaemon::Incus, InstanceDaemon::Lxd];

pub struct IncusInstancesGroup {
    pub probes: BTreeMap<InstanceDaemon, LatestSourceValue<InstanceDaemonProbe>>,
    pub listings:
        BTreeMap<InstanceDaemon, LatestSourceValue<FamilyListings<DaemonInstanceListing>>>,
    pub details: BTreeMap<InstanceDaemon, LatestSourceValue<FamilyDetails<DaemonInstance>>>,
    pub instances: BTreeMap<String, IncusInstanceRow>,
    pub restored: RestoredStates,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum IncusInstancesMessage {
    Probe(
        InstanceDaemon,
        Result<Arc<InstanceDaemonProbe>, <InstanceDaemonProbe as Source>::SourceError>,
    ),
    Listings(
        InstanceDaemon,
        Result<
            Arc<FamilyListings<DaemonInstanceListing>>,
            <FamilyListings<DaemonInstanceListing> as Source>::SourceError,
        >,
    ),
    Details(
        InstanceDaemon,
        Result<
            Arc<FamilyDetails<DaemonInstance>>,
            <FamilyDetails<DaemonInstance> as Source>::SourceError,
        >,
    ),
    Instance(String, IncusInstanceMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for IncusInstancesMessage {
    fn from(message: NodeStateMessage) -> Self {
        IncusInstancesMessage::State(message)
    }
}

fn incus_glyph() -> IconGlyph {
    Phosphor::CubeFocus(Weight::Regular).into()
}

impl Default for IncusInstancesGroup {
    fn default() -> Self {
        Self {
            probes: BTreeMap::new(),
            listings: BTreeMap::new(),
            details: BTreeMap::new(),
            instances: BTreeMap::new(),
            restored: RestoredStates::default(),
            state: GroupState::from(IndicatorGroupIdentity::sole(
                IndicatorGroupFamily::IncusInstances,
            )),
        }
    }
}

impl IncusInstancesGroup {
    fn probe_availability(&self, instance_daemon: InstanceDaemon) -> Option<Availability> {
        self.probes
            .get(&instance_daemon)?
            .get()
            .map(|probe| probe.daemon_availability)
    }

    fn status_look(&self) -> StatusLook {
        if WATCHED_DAEMONS.into_iter().any(|instance_daemon| {
            self.probe_availability(instance_daemon) == Some(Availability::Available)
        }) {
            StatusLook::default()
        } else {
            StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            }
        }
    }

    #[must_use]
    pub fn icon_view<'node>(&self, config: &Config) -> Element<'node, IncusInstancesMessage> {
        status_glyph(
            incus_glyph(),
            self.status_look(),
            config.theme.font.icon_size_px,
        )
    }

    fn daemon_records(&self, instance_daemon: InstanceDaemon) -> Vec<IncusRecord> {
        if let Some(details) = self.details.get(&instance_daemon)
            && let Some(instances) = details.get()
        {
            return instances
                .details
                .iter()
                .cloned()
                .map(|instance| IncusRecord::Detailed {
                    instance_daemon,
                    instance,
                    details: details.clone(),
                })
                .collect();
        }
        if self.probe_availability(instance_daemon) == Some(Availability::Unavailable) {
            return Vec::new();
        }
        match self.listings.get(&instance_daemon) {
            Some(listings @ LatestSourceValue::Failed(read_failure)) => {
                vec![IncusRecord::Unreadable {
                    instance_daemon,
                    listings: listings.clone(),
                    failure_label: engine_failure_label(read_failure),
                    failure_text: read_failure.to_string(),
                }]
            }
            Some(
                listings @ (LatestSourceValue::Current { value, .. }
                | LatestSourceValue::Stale { value, .. }),
            ) => value
                .listings
                .iter()
                .cloned()
                .map(|listing| IncusRecord::Listed {
                    instance_daemon,
                    listing,
                    listings: listings.clone(),
                })
                .collect(),
            Some(
                LatestSourceValue::Awaiting
                | LatestSourceValue::InputsMissing
                | LatestSourceValue::Absent(_),
            )
            | None => Vec::new(),
        }
    }

    fn reconcile_instances(&mut self) -> NodeAction<IncusInstancesMessage> {
        let records: Vec<IncusRecord> = WATCHED_DAEMONS
            .into_iter()
            .flat_map(|instance_daemon| self.daemon_records(instance_daemon))
            .collect();
        self.instances = reconciled_rows(
            take(&mut self.instances),
            records,
            &self.state,
            &self.restored,
            IncusRecord::name,
            |kept: IncusInstanceRow, record| IncusInstanceRow { record, ..kept },
            |record, state| IncusInstanceRow { record, state },
        );
        NodeAction::None
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, IncusInstancesMessage>> {
        self.instances
            .iter()
            .map(|(name, instance)| {
                instance.state.menu_item(
                    instance
                        .view(
                            config,
                            clock,
                            DrawPlacement::MenuRow(layout),
                            (),
                            &self.state,
                        )
                        .map(move |message| IncusInstancesMessage::Instance(name.clone(), message)),
                    &self.state,
                )
            })
            .collect()
    }

    fn forward_to_instances(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<IncusInstancesMessage> {
        NodeAction::Batch(
            self.instances
                .iter_mut()
                .map(|(name, instance)| {
                    let name = name.clone();
                    instance
                        .update(
                            IncusInstanceMessage::State(message.clone()),
                            config,
                            clock,
                            &self.state,
                        )
                        .map(move |message| IncusInstancesMessage::Instance(name.clone(), message))
                })
                .collect(),
        )
    }
}

impl PanelNode for IncusInstancesGroup {
    type Message = IncusInstancesMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, IncusInstancesMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(glyph_looks(
                        incus_glyph(),
                        self.status_look(),
                        config.theme.font.icon_size_px,
                    ))
                    .value(Space::new())
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let pinned_group: Vec<Element<'node, _>> = match self.state.pin {
                    PinState::Pinned => {
                        vec![PanelItem::new(self.icon_view(config)).group_view(&self.state, config)]
                    }
                    PinState::Unpinned => Vec::new(),
                };
                Row::with_children(
                    pinned_group.into_iter().chain(
                        self.instances
                            .iter()
                            .filter(|(_name, row)| {
                                row.state.effective_pin(&self.state) == PinState::Pinned
                            })
                            .map(|(name, row)| {
                                row.view(config, clock, DrawPlacement::PanelItem, (), &self.state)
                                    .map(move |message| {
                                        IncusInstancesMessage::Instance(name.clone(), message)
                                    })
                            }),
                    ),
                )
                .align_y(Alignment::Center)
                .into()
            }
            DrawPlacement::Handle(_) => self.icon_view(config),
        }
    }

    fn update(
        &mut self,
        message: IncusInstancesMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<IncusInstancesMessage> {
        match message {
            IncusInstancesMessage::Probe(instance_daemon, delivery) => {
                self.probes
                    .entry(instance_daemon)
                    .or_default()
                    .receive_pushed(delivery);
                self.reconcile_instances()
            }
            IncusInstancesMessage::Listings(instance_daemon, delivery) => {
                self.listings
                    .entry(instance_daemon)
                    .or_default()
                    .receive_polled(delivery, clock);
                self.reconcile_instances()
            }
            IncusInstancesMessage::Details(instance_daemon, delivery) => {
                self.details
                    .entry(instance_daemon)
                    .or_default()
                    .receive_polled(delivery, clock);
                self.reconcile_instances()
            }
            IncusInstancesMessage::Instance(name, message) => {
                let Some(instance) = self.instances.get_mut(&name) else {
                    return NodeAction::None;
                };
                instance
                    .update(message, config, clock, &self.state)
                    .map(move |message| IncusInstancesMessage::Instance(name.clone(), message))
            }
            IncusInstancesMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.restored.update(&message);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_instances(&message, config, clock),
                ])
            }
            IncusInstancesMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_instances(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<IncusInstancesMessage> {
        let rows_liveness = || {
            self.instances
                .values()
                .map(|instance| instance.state.liveness(&self.state))
        };
        let listed = self.state.liveness() != Liveness::Closed
            || rows_liveness().any(|liveness| liveness != Liveness::Closed);
        let detailed = self.state.liveness() == Liveness::Open
            || rows_liveness().any(|liveness| liveness == Liveness::Open);
        Subscription::batch(WATCHED_DAEMONS.into_iter().flat_map(|instance_daemon| {
            [
                pushed_subscription::<InstanceDaemonProbe>(instance_daemon)
                    .with(instance_daemon)
                    .map(|(key, fetch)| IncusInstancesMessage::Probe(key, fetch)),
                if listed {
                    polled_subscription::<FamilyListings<DaemonInstanceListing>>(instance_daemon)
                        .with(instance_daemon)
                        .map(|(key, fetch)| IncusInstancesMessage::Listings(key, fetch))
                } else {
                    Subscription::none()
                },
                if detailed {
                    polled_subscription::<FamilyDetails<DaemonInstance>>(instance_daemon)
                        .with(instance_daemon)
                        .map(|(key, fetch)| IncusInstancesMessage::Details(key, fetch))
                } else {
                    Subscription::none()
                },
            ]
        }))
    }
}

impl IncusInstancesGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::IncusInstances.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        self.instances
            .get(&row.to_string())
            .map(|instance| instance.hover_card(config, clock, (), &self.state))
    }
}
