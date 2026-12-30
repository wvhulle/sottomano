use sottomano_panel_nodes::group_indicators::node_tree::{
    GroupNode, KeyedGroupMessage, ListedIndicator, group_state_changed, replace_indicators,
};
use sottomano_surfaces::{
    glyph_icons::icon_glyph::IconGlyph, menu_handles::menu_group_keys::VirtualizationGroupKey,
    shell_theme::engaged_looks::status_glyph,
};

use crate::virtualization_menu::{VirtualizationMenu, menu_routing::VirtualizationMenuMessage};
mod incus_instance_indicator;
mod incus_instance_record;
use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    DrawPlacement, GroupHeadline, GroupState, HeadlineValue, IndicatorNode, KeyedChildEvent,
    Liveness, NodeAction, NodeGestures, NodeStateMessage, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::guest_indicators::GuestName,
    shell_theme::status_look::{Activity, StatusLook},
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

#[derive(Default)]
pub struct IncusInstancesGroup {
    pub probes: BTreeMap<InstanceDaemon, LatestSourceValue<InstanceDaemonProbeSource>>,
    pub listings: BTreeMap<InstanceDaemon, LatestSourceValue<DaemonInstanceListingsSource>>,
    pub details: BTreeMap<InstanceDaemon, LatestSourceValue<DaemonInstancesSource>>,
    pub indicators: BTreeMap<GuestName, Box<dyn IndicatorNode<IncusInstancesGroup>>>,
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for IncusInstancesGroup {
    type ChildKey = GuestName;
    type Child = dyn IndicatorNode<IncusInstancesGroup>;
    type ChildMessage = GuestPowerMessage;
    type ChildInput<'parent> = ();
    type Message = IncusInstancesMessage;

    fn child_keys(&self) -> impl Iterator<Item = GuestName> {
        self.indicators.keys().cloned()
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

    fn reconcile_instances(&mut self, group_key: VirtualizationGroupKey) {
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
        replace_indicators(&mut self.indicators, instances, &group_key, &self.state);
    }
}

impl GroupNode for IncusInstancesGroup {
    type Parent = VirtualizationMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![
            ListedIndicator::discovered(
                Phosphor::Package(Weight::Regular).into(),
                "Each instance",
                IncusInstanceIndicator::listed_sections(),
            )
            .pressed(&IncusInstanceIndicator::listed_presses()),
        ]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input(&self, (): ()) {}

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::CubeFocus(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        _input: (),
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: status_glyph(
                self.node_glyph(),
                self.status_look(),
                config.theme.font.icon_size_px,
            ),
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &VirtualizationGroupKey,
        message: IncusInstancesMessage,
        _input: (),
        config: &Config,
        clock: Clock,
    ) -> NodeAction<IncusInstancesMessage> {
        match message {
            IncusInstancesMessage::Probe(instance_daemon, delivery) => {
                self.probes
                    .entry(instance_daemon)
                    .or_default()
                    .receive(delivery, clock);
                self.reconcile_instances(*group_key);
                NodeAction::None
            }
            IncusInstancesMessage::Listings(instance_daemon, delivery) => {
                self.listings
                    .entry(instance_daemon)
                    .or_default()
                    .receive(delivery, clock);
                self.reconcile_instances(*group_key);
                NodeAction::None
            }
            IncusInstancesMessage::Details(instance_daemon, delivery) => {
                self.details
                    .entry(instance_daemon)
                    .or_default()
                    .receive(delivery, clock);
                self.reconcile_instances(*group_key);
                NodeAction::None
            }
            IncusInstancesMessage::Indicator(KeyedChildEvent { key, event }) => {
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    (),
                    group_key,
                    &self.state,
                    config,
                    clock,
                )
            }
            IncusInstancesMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(&self, _input: (), _config: &Config) -> Subscription<IncusInstancesMessage> {
        let liveness = self
            .liveness_among(self.child_keys(), &self.state)
            .min(self.state.liveness());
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

impl From<KeyedGroupMessage<VirtualizationGroupKey, IncusInstancesMessage>>
    for VirtualizationMenuMessage
{
    fn from(keyed: KeyedGroupMessage<VirtualizationGroupKey, IncusInstancesMessage>) -> Self {
        VirtualizationMenuMessage::IncusInstances(keyed.message)
    }
}

impl TryFrom<VirtualizationMenuMessage> for IncusInstancesMessage {
    type Error = VirtualizationMenuMessage;

    fn try_from(message: VirtualizationMenuMessage) -> Result<Self, VirtualizationMenuMessage> {
        match message {
            VirtualizationMenuMessage::IncusInstances(message) => Ok(message),
            other => Err(other),
        }
    }
}
