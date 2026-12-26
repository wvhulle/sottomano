use std::{collections::BTreeMap, iter::once};

use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row, Space},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CascadeGroup, DrawPlacement, Liveness, NodeAction, NodeStateMessage, PanelNode, RestoredStates,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    menu_handles::node_key::NodeKey,
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::pci_gpu_samples::{
        GpuClocksSource, GpuDiscovery, GpuDiscoverySource, GpuProcessesSource, GpuRuntimePower,
        GpuRuntimePowerSource, GpuSnapshotSource, PciBusId,
    },
};
use sottomano_toml_config::Config;

use self::{
    gpu_card::{GpuCard, GpuCardMessage},
    gpu_clock_speed::GpuCoreClockMessage,
    gpu_device_access::{GpuDevice, GpuDeviceAccess},
    gpu_memory_use::GpuMemoryUseMessage,
};

mod gpu_card;
mod gpu_card_lookup;
mod gpu_clock_speed;
mod gpu_device_access;
mod gpu_load;
mod gpu_memory_use;
mod gpu_power;
mod gpu_temperature;

pub struct GpuGroup {
    pub discovery: LatestSourceValue<GpuDiscoverySource>,
    pub cards: BTreeMap<PciBusId, GpuCard>,
    pub stored: RestoredStates,
}

#[derive(Debug, Clone)]
pub enum GpuMessage {
    Discovered(Result<GpuDiscovery, <GpuDiscoverySource as Source>::SourceError>),
    Instance(PciBusId, GpuCardMessage),
    Shared(NodeStateMessage),
}

fn instance_action(bus: &PciBusId, action: NodeAction<GpuCardMessage>) -> NodeAction<GpuMessage> {
    let bus = bus.clone();
    action.map(move |message| GpuMessage::Instance(bus.clone(), message))
}

fn card_feeds(card: &GpuCard) -> Subscription<GpuMessage> {
    let runtime_power = source_subscription(GpuRuntimePowerSource {
        pci_bus_id: card.bus.clone(),
    })
    .with(card.bus.clone())
    .map(|(bus, delivery)| GpuMessage::Instance(bus, GpuCardMessage::RuntimePower(delivery)));
    let (GpuRuntimePower::Awake, GpuDeviceAccess::Readable { handle, .. }) =
        (card.device.runtime_power, &card.device.access)
    else {
        return runtime_power;
    };
    let snapshot = if card.snapshot_readers_live() {
        source_subscription(GpuSnapshotSource {
            gpu_handle: handle.clone(),
        })
        .with(card.bus.clone())
        .map(|(bus, delivery)| GpuMessage::Instance(bus, GpuCardMessage::Snapshot(delivery)))
    } else {
        Subscription::none()
    };
    let clocks = match card.gpu_core_clock.state.liveness(&card.state) {
        Liveness::Open => source_subscription(GpuClocksSource {
            gpu_handle: handle.clone(),
        })
        .with(card.bus.clone())
        .map(|(bus, delivery)| {
            GpuMessage::Instance(
                bus,
                GpuCardMessage::GpuCoreClock(GpuCoreClockMessage::Clocks(delivery)),
            )
        }),
        Liveness::Shown | Liveness::Closed => Subscription::none(),
    };
    let processes = match card.gpu_memory_use.state.liveness(&card.state) {
        Liveness::Open => source_subscription(GpuProcessesSource {
            gpu_handle: handle.clone(),
        })
        .with(card.bus.clone())
        .map(|(bus, delivery)| {
            GpuMessage::Instance(
                bus,
                GpuCardMessage::GpuMemoryUse(GpuMemoryUseMessage::Processes(delivery)),
            )
        }),
        Liveness::Shown | Liveness::Closed => Subscription::none(),
    };
    Subscription::batch([runtime_power, snapshot, clocks, processes])
}

impl Default for GpuGroup {
    fn default() -> Self {
        Self {
            discovery: LatestSourceValue::default(),
            cards: BTreeMap::new(),
            stored: RestoredStates::Unrestored,
        }
    }
}

impl GpuGroup {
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
                    IndicatorGroupKey::durable(
                        IndicatorGroupFamily::Gpu,
                        gpu.bus.bus_address.clone(),
                    ),
                    GpuDevice {
                        model: gpu.model.clone(),
                        access: match &gpu.handle {
                            Ok(handle) => GpuDeviceAccess::Readable {
                                handle: handle.clone(),
                                snapshot: LatestSourceValue::default(),
                            },
                            Err(failure) => GpuDeviceAccess::Unreadable {
                                handle_failure: failure.clone(),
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
                                (),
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
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, GpuMessage>> {
        self.awake_cards()
            .map(|card| {
                let instance_key = card.bus.clone();
                CascadeGroup::with_rows_when_open(
                    card.state.key.clone(),
                    card.view(
                        config,
                        clock,
                        DrawPlacement::GroupRow(layout),
                        &self.discovery,
                        (),
                    ),
                    open_submenus,
                    || card.rows_view(&self.discovery, config, clock, layout),
                )
                .map(move |message| GpuMessage::Instance(instance_key.clone(), message))
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        group_key: &IndicatorGroupKey,
        row: &NodeName,
        config: &Config,
        clock: Clock,
    ) -> Option<HoverCard> {
        match self
            .cards
            .values()
            .find(|card| card.state.key == *group_key)
        {
            Some(card) => card.card(&self.discovery, row, config, clock),
            None => None,
        }
    }
}

impl PanelNode for GpuGroup {
    type Message = GpuMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, GpuMessage> {
        let layout = match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => layout,
            DrawPlacement::PanelItem => {
                return Row::with_children(self.awake_cards().map(|card| {
                    let instance_key = card.bus.clone();
                    card.view(config, clock, DrawPlacement::PanelItem, &self.discovery, ())
                        .map(move |message| GpuMessage::Instance(instance_key.clone(), message))
                }))
                .into();
            }
            DrawPlacement::Handle(_) => return Space::new().into(),
        };
        Column::with_children(self.awake_cards().map(|card| {
            let bus = card.bus.clone();
            card.view(
                config,
                clock,
                DrawPlacement::GroupRow(layout),
                &self.discovery,
                (),
            )
            .map(move |message| GpuMessage::Instance(bus.clone(), message))
        }))
        .into()
    }

    fn update(
        &mut self,
        message: GpuMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<GpuMessage> {
        match message {
            GpuMessage::Discovered(delivery) => {
                self.discovery.receive(delivery, clock);
                self.reconcile_cards(config, clock)
            }
            GpuMessage::Instance(bus, message) => match self.cards.get_mut(&bus) {
                Some(card) => instance_action(&bus, card.update(message, config, clock, ())),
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
                                card.update(
                                    GpuCardMessage::State(shared.clone()),
                                    config,
                                    clock,
                                    (),
                                ),
                            )
                        })
                        .collect(),
                )
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<GpuMessage> {
        Subscription::batch(
            once(source_subscription(GpuDiscoverySource).map(GpuMessage::Discovered))
                .chain(self.cards.values().map(card_feeds)),
        )
    }
}
