mod incus_instance_indicator;
mod incus_instance_record;
use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeStateMessage, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::guest_indicators::GuestName,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    Source,
    backing_service_availability::Availability,
    incus_instances::{
        DaemonInstance, DaemonInstanceListing, DaemonInstanceListingsSource, DaemonInstancesSource,
        InstanceDaemon, InstanceDaemonProbe, InstanceDaemonProbeSource,
    },
};
use sottomano_toml_config::Config;

pub use self::{
    incus_instance_indicator::IncusInstanceIndicator, incus_instance_record::IncusRecord,
};
use super::{engine_containers::engine_failure_label, guest_power::GuestPowerMessage};

const WATCHED_DAEMONS: [InstanceDaemon; 2] = [InstanceDaemon::Incus, InstanceDaemon::Lxd];

pub struct IncusInstancesGroup {
    pub probes: BTreeMap<InstanceDaemon, LatestSourceValue<InstanceDaemonProbeSource>>,
    pub listings: BTreeMap<InstanceDaemon, LatestSourceValue<DaemonInstanceListingsSource>>,
    pub details: BTreeMap<InstanceDaemon, LatestSourceValue<DaemonInstancesSource>>,
    pub indicators: ChildNodes<IncusInstancesGroup>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum IncusInstancesMessage {
    Probe(
        InstanceDaemon,
        Result<InstanceDaemonProbe, <InstanceDaemonProbeSource as Source>::SourceError>,
    ),
    Listings(
        InstanceDaemon,
        Result<Vec<DaemonInstanceListing>, <DaemonInstanceListingsSource as Source>::SourceError>,
    ),
    Details(
        InstanceDaemon,
        Result<Vec<DaemonInstance>, <DaemonInstancesSource as Source>::SourceError>,
    ),
    Indicator(KeyedChildEvent<GuestName, GuestPowerMessage>),
    State(NodeStateMessage),
}

impl Default for IncusInstancesGroup {
    fn default() -> Self {
        Self {
            probes: BTreeMap::new(),
            listings: BTreeMap::new(),
            details: BTreeMap::new(),
            indicators: ChildNodes::default(),
            state: GroupState::from(IndicatorGroupKey::sole(
                IndicatorGroupFamily::IncusInstances,
            )),
        }
    }
}

impl From<KeyedChildEvent<GuestName, GuestPowerMessage>> for IncusInstancesMessage {
    fn from(event: KeyedChildEvent<GuestName, GuestPowerMessage>) -> Self {
        IncusInstancesMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for IncusInstancesMessage {
    fn from(message: NodeStateMessage) -> Self {
        IncusInstancesMessage::State(message)
    }
}

impl Index<GuestName> for IncusInstancesGroup {
    type Output = dyn IndicatorNode<IncusInstancesGroup>;

    fn index(&self, key: GuestName) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for IncusInstancesGroup {
    type ChildKey = GuestName;
    type Child = dyn IndicatorNode<IncusInstancesGroup>;
    type ChildMessage = GuestPowerMessage;
    type ChildInput<'parent> = ();
    type Message = IncusInstancesMessage;

    fn child_keys(&self) -> impl Iterator<Item = GuestName> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for IncusInstancesGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::IncusInstances.title())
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

    fn daemon_records(&self, instance_daemon: InstanceDaemon) -> Vec<IncusRecord> {
        if let Some(details) = self.details.get(&instance_daemon)
            && let Some(instances) = details.get()
        {
            return instances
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

    fn reconcile_instances(&mut self) {
        let instances = WATCHED_DAEMONS
            .into_iter()
            .flat_map(|instance_daemon| self.daemon_records(instance_daemon))
            .map(|record| {
                (
                    GuestName::from(record.name()),
                    IncusInstanceIndicator::from(record),
                )
            })
            .collect();
        self.indicators.replace_quiet(&self.state, instances);
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, IncusInstancesMessage>> {
        self.indicators
            .menu_rows((), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, IncusInstancesMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: status_glyph(
                    Phosphor::CubeFocus(Weight::Regular).into(),
                    self.status_look(),
                    config.theme.font.icon_size_px,
                ),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            (),
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        self.indicators.named_card(row, (), config, clock)
    }

    pub fn update(
        &mut self,
        message: IncusInstancesMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<IncusInstancesMessage> {
        match message {
            IncusInstancesMessage::Probe(instance_daemon, delivery) => {
                self.probes
                    .entry(instance_daemon)
                    .or_default()
                    .receive(delivery, clock);
                self.reconcile_instances();
                NodeAction::None
            }
            IncusInstancesMessage::Listings(instance_daemon, delivery) => {
                self.listings
                    .entry(instance_daemon)
                    .or_default()
                    .receive(delivery, clock);
                self.reconcile_instances();
                NodeAction::None
            }
            IncusInstancesMessage::Details(instance_daemon, delivery) => {
                self.details
                    .entry(instance_daemon)
                    .or_default()
                    .receive(delivery, clock);
                self.reconcile_instances();
                NodeAction::None
            }
            IncusInstancesMessage::Indicator(KeyedChildEvent { key, event }) => self
                .indicators
                .update(key, event, (), &self.state, config, clock),
            IncusInstancesMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self) -> Subscription<IncusInstancesMessage> {
        let liveness = self.indicators.widest_liveness(&self.state);
        Subscription::batch(WATCHED_DAEMONS.into_iter().flat_map(|instance_daemon| {
            [
                source_subscription(InstanceDaemonProbeSource { instance_daemon })
                    .with(instance_daemon)
                    .map(|(key, fetch)| IncusInstancesMessage::Probe(key, fetch)),
                if liveness == Liveness::Closed {
                    Subscription::none()
                } else {
                    source_subscription(DaemonInstanceListingsSource { instance_daemon })
                        .with(instance_daemon)
                        .map(|(key, fetch)| IncusInstancesMessage::Listings(key, fetch))
                },
                if liveness == Liveness::Open {
                    source_subscription(DaemonInstancesSource { instance_daemon })
                        .with(instance_daemon)
                        .map(|(key, fetch)| IncusInstancesMessage::Details(key, fetch))
                } else {
                    Subscription::none()
                },
            ]
        }))
    }
}
