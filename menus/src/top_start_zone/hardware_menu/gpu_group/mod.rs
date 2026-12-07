use std::{collections::BTreeMap, iter::once};

use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row, Space},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
};
use sottomano_system_readings::{
    SnapshotDelivery,
    cpu_memory_compute::pci_gpu_samples::{
        GpuClocks, GpuDiscovery, GpuProcesses, GpuRuntimePower, GpuSnapshot, PciBusId,
    },
};
use sottomano_toml_config::Config;

use self::{
    gpu_card::{GpuCard, GpuCardMessage},
    gpu_clock_speed::GpuCoreClockMessage,
    gpu_device_access::{GpuDevice, GpuDeviceAccess},
    gpu_memory_use::GpuMemoryUseMessage,
};
use crate::group_indicators::{
    node_tree::{
        CascadeGroup, Liveness, NodeAction, NodeCard, NodeFeed, NodePlace, NodeStateMessage,
        PanelNode, RestoredStates,
    },
    snapshot_absence::AbsenceCause,
    subscribed_snapshot::SubscribedSnapshot,
};

mod gpu_card;
mod gpu_clock_speed;
mod gpu_device_access;
mod gpu_load;
mod gpu_memory_use;
mod gpu_power;
mod gpu_temperature;

pub struct GpuGroup {
    pub discovery: SubscribedSnapshot<GpuDiscovery>,
    pub cards: BTreeMap<PciBusId, GpuCard>,
    pub stored: RestoredStates,
}

#[derive(Debug, Clone)]
pub enum GpuMessage {
    Discovered(SnapshotDelivery<GpuDiscovery>),
    Instance(PciBusId, GpuCardMessage),
    Shared(NodeStateMessage),
}

fn instance_action(bus: &PciBusId, action: NodeAction<GpuCardMessage>) -> NodeAction<GpuMessage> {
    let bus = bus.clone();
    action.map(move |message| GpuMessage::Instance(bus.clone(), message))
}

fn card_feeds(card: &GpuCard) -> Subscription<GpuMessage> {
    let runtime_power = NodeFeed::keyed::<GpuRuntimePower, PciBusId>(
        card.bus.clone(),
        card.bus.clone(),
        |bus, delivery| GpuMessage::Instance(bus, GpuCardMessage::RuntimePower(delivery)),
    )
    .subscription();
    let (GpuRuntimePower::Awake, GpuDeviceAccess::Readable { handle, .. }) =
        (card.device.runtime_power, &card.device.access)
    else {
        return runtime_power;
    };
    let snapshot = if card.snapshot_readers_live() {
        NodeFeed::keyed::<GpuSnapshot, PciBusId>(
            handle.clone(),
            card.bus.clone(),
            |bus, delivery| GpuMessage::Instance(bus, GpuCardMessage::Snapshot(delivery)),
        )
        .subscription()
    } else {
        Subscription::none()
    };
    let clocks = match card.gpu_core_clock.state.liveness() {
        Liveness::Open => NodeFeed::keyed::<GpuClocks, PciBusId>(
            handle.clone(),
            card.bus.clone(),
            |bus, delivery| {
                GpuMessage::Instance(
                    bus,
                    GpuCardMessage::GpuCoreClock(GpuCoreClockMessage::Clocks(delivery)),
                )
            },
        )
        .subscription(),
        Liveness::Pinned | Liveness::Watched | Liveness::Closed => Subscription::none(),
    };
    let processes = match card.gpu_memory_use.state.liveness() {
        Liveness::Open => NodeFeed::keyed::<GpuProcesses, PciBusId>(
            handle.clone(),
            card.bus.clone(),
            |bus, delivery| {
                GpuMessage::Instance(
                    bus,
                    GpuCardMessage::GpuMemoryUse(GpuMemoryUseMessage::Processes(delivery)),
                )
            },
        )
        .subscription(),
        Liveness::Pinned | Liveness::Watched | Liveness::Closed => Subscription::none(),
    };
    Subscription::batch([runtime_power, snapshot, clocks, processes])
}

impl GpuGroup {
    #[must_use]
    pub fn new() -> Self {
        Self {
            discovery: SubscribedSnapshot::default(),
            cards: BTreeMap::new(),
            stored: RestoredStates::Unrestored,
        }
    }

    fn reconcile_cards(&mut self, config: &Config, clock: Clock) -> NodeAction<GpuMessage> {
        let Some(discovery) = self.discovery.get() else {
            return NodeAction::None;
        };
        self.cards
            .retain(|bus, _card| discovery.gpus.iter().any(|gpu| gpu.bus == *bus));
        let fresh_cards: Vec<GpuCard> = discovery
            .gpus
            .iter()
            .filter(|gpu| !self.cards.contains_key(&gpu.bus))
            .map(|gpu| {
                GpuCard::new(
                    gpu.bus.clone(),
                    IndicatorGroupIdentity::durable(
                        IndicatorGroupFamily::Gpu,
                        gpu.bus.bus_address.clone(),
                    ),
                    GpuDevice {
                        model: gpu.model.clone(),
                        access: match &gpu.handle {
                            Ok(handle) => GpuDeviceAccess::Readable {
                                handle: handle.clone(),
                                snapshot: SubscribedSnapshot::default(),
                            },
                            Err(failure) => GpuDeviceAccess::Unreadable {
                                handle_failure: AbsenceCause::FetchFailed(failure.clone()),
                            },
                        },
                        runtime_power: GpuRuntimePower::Unreported,
                    },
                )
            })
            .collect();
        let fresh_buses: Vec<PciBusId> = fresh_cards.iter().map(|card| card.bus.clone()).collect();
        self.cards
            .extend(fresh_cards.into_iter().map(|card| (card.bus.clone(), card)));
        let names = NodeName::numbered_namesakes(
            self.cards
                .values()
                .map(|card| card.device.model.names.preferred_name().to_owned()),
        );
        self.cards
            .values_mut()
            .zip(names)
            .for_each(|(card, name)| card.name = name);
        match &self.stored {
            RestoredStates::Unrestored => NodeAction::None,
            RestoredStates::Restored(stored) => NodeAction::Batch(
                fresh_buses
                    .iter()
                    .filter_map(|bus| {
                        let card = self.cards.get_mut(bus)?;
                        Some(instance_action(
                            bus,
                            card.update(
                                GpuCardMessage::State(NodeStateMessage::Restore(stored.clone())),
                                config,
                                clock,
                            ),
                        ))
                    })
                    .collect(),
            ),
        }
    }

    fn awake_cards(&self) -> impl Iterator<Item = &GpuCard> {
        self.cards
            .values()
            .filter(|card| card.device.runtime_power == GpuRuntimePower::Awake)
    }

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<CascadeGroup<'node, GpuMessage>> {
        self.awake_cards()
            .map(|card| {
                let instance_key = card.bus.clone();
                CascadeGroup {
                    identity: card.state.identity.clone(),
                    header: card.view(config, clock, NodePlace::MenuHeader(layout)),
                    rows: card.rows_view(config, clock, layout),
                }
                .map(move |message| GpuMessage::Instance(instance_key.clone(), message))
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        identity: &IndicatorGroupIdentity,
        row: &NodeName,
        config: &Config,
    ) -> NodeCard {
        match self
            .cards
            .values()
            .find(|card| card.state.identity == *identity)
        {
            Some(card) => card.card(row, config),
            None => NodeCard::default(),
        }
    }
}

impl PanelNode for GpuGroup {
    type Message = GpuMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, GpuMessage> {
        let layout = match place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => layout,
            NodePlace::PanelItem => {
                return Row::with_children(self.awake_cards().map(|card| {
                    let instance_key = card.bus.clone();
                    card.view(config, clock, NodePlace::PanelItem)
                        .map(move |message| GpuMessage::Instance(instance_key.clone(), message))
                }))
                .into();
            }
            NodePlace::Handle(_) => return Space::new().into(),
        };
        Column::with_children(self.awake_cards().map(|card| {
            let bus = card.bus.clone();
            card.view(config, clock, NodePlace::MenuHeader(layout))
                .map(move |message| GpuMessage::Instance(bus.clone(), message))
        }))
        .into()
    }

    fn update(
        &mut self,
        message: GpuMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<GpuMessage> {
        match message {
            GpuMessage::Discovered(delivery) => {
                self.discovery.receive(delivery, clock);
                self.reconcile_cards(config, clock)
            }
            GpuMessage::Instance(bus, message) => match self.cards.get_mut(&bus) {
                Some(card) => instance_action(&bus, card.update(message, config, clock)),
                None => NodeAction::None,
            },
            GpuMessage::Shared(shared) => {
                self.stored.update(&shared);
                NodeAction::Batch(
                    self.cards
                        .values_mut()
                        .map(|card| {
                            let bus = card.bus.clone();
                            instance_action(
                                &bus,
                                card.update(GpuCardMessage::State(shared.clone()), config, clock),
                            )
                        })
                        .collect(),
                )
            }
        }
    }

    fn subscription(&self, _config: &Config) -> Subscription<GpuMessage> {
        Subscription::batch(
            once(
                NodeFeed::snapshot_feed::<GpuDiscovery>((), GpuMessage::Discovered).subscription(),
            )
            .chain(self.cards.values().map(card_feeds)),
        )
    }
}
