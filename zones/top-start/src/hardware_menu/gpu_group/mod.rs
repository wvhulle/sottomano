use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    iter::once,
    ops::Index,
};

use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row, Space},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, RestoredStates,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    menu_handles::node_key::NodeKey,
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::pci_gpu_samples::{
        GpuDiscovery, GpuDiscoverySource, GpuRuntimePower, PciBusId,
    },
};
use sottomano_toml_config::Config;

use self::{
    gpu_card::{GpuCard, GpuCardMessage},
    gpu_device_access::{GpuDevice, GpuDeviceAccess},
};

mod gpu_card;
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

impl Index<PciBusId> for GpuGroup {
    type Output = GpuCard;

    fn index(&self, bus: PciBusId) -> &Self::Output {
        &self.cards[&bus]
    }
}

impl Display for GpuGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Gpu.title())
    }
}

impl PanelNode for GpuGroup {
    type ChildKey = PciBusId;
    type Child = GpuCard;
    type ChildMessage = GpuCardMessage;
    type ChildInput<'parent> = &'parent LatestSourceValue<GpuDiscoverySource>;
    type Message = GpuMessage;

    fn child_keys(&self) -> impl Iterator<Item = PciBusId> {
        self.cards.keys().cloned()
    }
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
        let fresh_cards: BTreeMap<PciBusId, GpuCard> = discovery
            .gpus
            .iter()
            .filter(|gpu| !self.cards.contains_key(&gpu.bus))
            .map(|gpu| {
                let card = GpuCard::new(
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
                );
                (gpu.bus.clone(), card)
            })
            .collect();
        let fresh_buses: Vec<PciBusId> = fresh_cards.keys().cloned().collect();
        self.cards.extend(fresh_cards);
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
                                &self.discovery,
                                config,
                                clock,
                            ),
                        ))
                    })
                    .collect(),
            ),
        }
    }

    fn awake_buses(&self) -> impl Iterator<Item = &PciBusId> {
        self.cards
            .iter()
            .filter(|(_bus, card)| card.device.runtime_power == GpuRuntimePower::Awake)
            .map(|(bus, _card)| bus)
    }

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, GpuMessage>> {
        self.awake_buses()
            .map(|bus| {
                let card = &self.cards[bus];
                let instance_key = bus.clone();
                CascadeGroup::with_rows_when_open(
                    card.state.key.clone(),
                    card.view(
                        config,
                        clock,
                        DrawPlacement::GroupRow(layout),
                        &self.discovery,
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
    ) -> CardOffer {
        match self
            .cards
            .values()
            .find(|card| card.state.key == *group_key)
        {
            Some(card) => card.card(&self.discovery, row, config, clock),
            None => CardOffer::NoCard,
        }
    }
}

impl GpuGroup {
    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, GpuMessage> {
        let layout = match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => layout,
            DrawPlacement::PanelItem => {
                return Row::with_children(self.awake_buses().map(|bus| {
                    let card = &self.cards[bus];
                    let instance_key = bus.clone();
                    card.view(config, clock, DrawPlacement::PanelItem, &self.discovery)
                        .map(move |message| GpuMessage::Instance(instance_key.clone(), message))
                }))
                .into();
            }
            DrawPlacement::Handle(_) => return Space::new().into(),
        };
        Column::with_children(self.awake_buses().map(|bus| {
            let card = &self.cards[bus];
            let bus = bus.clone();
            card.view(
                config,
                clock,
                DrawPlacement::GroupRow(layout),
                &self.discovery,
            )
            .map(move |message| GpuMessage::Instance(bus.clone(), message))
        }))
        .into()
    }

    pub fn update(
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
                Some(card) => {
                    instance_action(&bus, card.update(message, &self.discovery, config, clock))
                }
                None => NodeAction::None,
            },
            GpuMessage::Shared(shared) => {
                self.stored.update(&shared);
                NodeAction::Batch(
                    self.cards
                        .iter_mut()
                        .map(|(bus, card)| {
                            instance_action(
                                bus,
                                card.update(
                                    GpuCardMessage::State(shared.clone()),
                                    &self.discovery,
                                    config,
                                    clock,
                                ),
                            )
                        })
                        .collect(),
                )
            }
        }
    }

    pub fn subscription(&self, config: &Config) -> Subscription<GpuMessage> {
        Subscription::batch(
            once(source_subscription(GpuDiscoverySource).map(GpuMessage::Discovered)).chain(
                self.cards.iter().map(|(bus, card)| {
                    card.subscription(bus, &self.discovery, config)
                        .with(bus.clone())
                        .map(|(bus, message)| GpuMessage::Instance(bus, message))
                }),
            ),
        )
    }
}
