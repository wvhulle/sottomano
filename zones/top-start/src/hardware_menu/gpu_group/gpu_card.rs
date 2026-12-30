use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, DrawPlacement, GroupHeadline, GroupNode, GroupState, IndicatorNode, KeyedChildEvent,
    Liveness, NodeAction, NodeGestures, NodeStateMessage, Presence, group_state_changed,
    panel_node::PanelNode, toasting_indicator,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::shown_hover_card::AlertWatch, latest_source_value::LatestSourceValue,
    },
    indicator_group_key::NodeName,
    indicator_keys::gpu_indicators::GpuIndicatorKey,
    menu_handles::menu_group_keys::HardwareGroupKey,
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::pci_gpu_samples::{
        GpuClocks, GpuClocksSource, GpuDiscoverySource, GpuProcesses, GpuProcessesSource,
        GpuRuntimePower, GpuRuntimePowerSource, GpuSnapshot, GpuSnapshotSource, PciBusId,
    },
};
use sottomano_toml_config::Config;

use super::{
    gpu_clock_speed::GpuCoreClock,
    gpu_device_access::{GpuDevice, GpuDeviceAccess},
    gpu_load::GpuLoad,
    gpu_memory_use::GpuMemoryUse,
    gpu_power::GpuPower,
    gpu_temperature::GpuTemperature,
};
use crate::hardware_menu::{HardwareInput, HardwareMenu};

pub struct GpuCard {
    pub name: NodeName,
    pub device: GpuDevice,
    pub indicators: BTreeMap<GpuIndicatorKey, Box<dyn IndicatorNode<GpuCard>>>,
    pub state: GroupState,
}

#[derive(Clone, Copy)]
pub struct GpuInput<'card> {
    pub device: &'card GpuDevice,
    pub discovery: &'card LatestSourceValue<GpuDiscoverySource>,
    pub group_state: &'card GroupState,
}

#[derive(Debug, Clone)]
pub enum GpuCardMessage {
    RuntimePower(Result<GpuRuntimePower, <GpuRuntimePowerSource as Source>::SourceError>),
    Snapshot(Result<GpuSnapshot, <GpuSnapshotSource as Source>::SourceError>),
    Indicator(KeyedChildEvent<GpuIndicatorKey, GpuIndicatorMessage>),
    State(NodeStateMessage),
}

#[derive(Debug, Clone)]
pub enum GpuIndicatorMessage {
    Clocks(Result<GpuClocks, <GpuClocksSource as Source>::SourceError>),
    Processes(Result<GpuProcesses, <GpuProcessesSource as Source>::SourceError>),
}

impl From<KeyedChildEvent<GpuIndicatorKey, GpuIndicatorMessage>> for GpuCardMessage {
    fn from(event: KeyedChildEvent<GpuIndicatorKey, GpuIndicatorMessage>) -> Self {
        GpuCardMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for GpuCardMessage {
    fn from(message: NodeStateMessage) -> Self {
        GpuCardMessage::State(message)
    }
}

impl Index<GpuIndicatorKey> for GpuCard {
    type Output = dyn IndicatorNode<GpuCard>;

    fn index(&self, key: GpuIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for GpuCard {
    type ChildKey = GpuIndicatorKey;
    type Child = dyn IndicatorNode<GpuCard>;
    type ChildMessage = GpuIndicatorMessage;
    type ChildInput<'parent> = GpuInput<'parent>;
    type Message = GpuCardMessage;

    fn child_keys(&self) -> impl Iterator<Item = GpuIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for GpuCard {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.name.fmt(formatter)
    }
}

pub fn gpu_indicators() -> BTreeMap<GpuIndicatorKey, Box<dyn IndicatorNode<GpuCard>>> {
    {
        let indicators: [(GpuIndicatorKey, Box<dyn IndicatorNode<GpuCard>>); 5] = [
            (GpuIndicatorKey::GpuLoad, Box::new(GpuLoad::default())),
            (
                GpuIndicatorKey::GpuCoreClock,
                Box::new(GpuCoreClock::default()),
            ),
            (
                GpuIndicatorKey::GpuMemoryUse,
                Box::new(GpuMemoryUse::default()),
            ),
            (
                GpuIndicatorKey::GpuTemperature,
                toasting_indicator(AlertWatch::Watched, GpuTemperature::default()),
            ),
            (GpuIndicatorKey::GpuPower, Box::new(GpuPower::default())),
        ];
        BTreeMap::from(indicators)
    }
}

impl GpuCard {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::CubeTransparent(Weight::Regular).into()
    }

    #[must_use]
    pub fn new(device: GpuDevice) -> Self {
        let state = GroupState::default();
        Self {
            name: NodeName::Named(device.model.names.preferred_name().to_owned().into()),
            device,
            indicators: gpu_indicators(),
            state,
        }
    }
}

impl GroupNode for GpuCard {
    type Parent = HardwareMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn presence(&self, _input: HardwareInput<'_>) -> Presence {
        match self.device.runtime_power {
            GpuRuntimePower::Awake => Presence::Listed,
            GpuRuntimePower::Asleep | GpuRuntimePower::Unreported => Presence::Unlisted,
        }
    }

    fn child_input<'node>(&'node self, input: HardwareInput<'node>) -> GpuInput<'node> {
        GpuInput {
            device: &self.device,
            discovery: input.gpu_discovery,
            group_state: &self.state,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn headline<'node>(
        &'node self,
        input: HardwareInput<'node>,
        config: &'node Config,
        clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
            value: self[GpuIndicatorKey::GpuLoad].headline_value(
                GpuIndicatorKey::GpuLoad,
                self.child_input(input),
                config,
                clock,
            ),
            gestures: NodeGestures::default(),
        }
    }

    fn headline_card<'node>(
        &'node self,
        input: HardwareInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        self[GpuIndicatorKey::GpuLoad].hover_card(self.child_input(input), config, clock)
    }

    fn update(
        &mut self,
        group_key: &HardwareGroupKey,
        message: GpuCardMessage,
        input: HardwareInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<GpuCardMessage> {
        match message {
            GpuCardMessage::RuntimePower(Ok(power)) => {
                self.device.runtime_power = power;
                NodeAction::None
            }
            GpuCardMessage::RuntimePower(_) => NodeAction::None,
            GpuCardMessage::Snapshot(delivery) => {
                let GpuDeviceAccess::Readable { snapshot, .. } = &mut self.device.access else {
                    return NodeAction::None;
                };
                snapshot.receive(delivery, clock);
                let input = GpuInput {
                    device: &self.device,
                    discovery: input.gpu_discovery,
                    group_state: &self.state,
                };
                [
                    GpuIndicatorKey::GpuMemoryUse,
                    GpuIndicatorKey::GpuTemperature,
                ]
                .into_iter()
                .map(|key| {
                    Self::readings_changed(
                        &mut self.indicators,
                        |changed_key| *changed_key == key,
                        input,
                        group_key,
                        config,
                        clock,
                    )
                })
                .collect()
            }
            GpuCardMessage::Indicator(KeyedChildEvent { key, event }) => {
                let input = GpuInput {
                    device: &self.device,
                    discovery: input.gpu_discovery,
                    group_state: &self.state,
                };
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    input,
                    group_key,
                    &self.state,
                    config,
                    clock,
                )
            }
            GpuCardMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn parent_reading_changed(
        &mut self,
        _group_key: &HardwareGroupKey,
        input: HardwareInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<GpuCardMessage> {
        if let Some(discovery) = input.gpu_discovery.get() {
            let model_names: BTreeMap<&PciBusId, String> = discovery
                .gpus
                .iter()
                .map(|gpu| (&gpu.bus, gpu.model.names.preferred_name().to_owned()))
                .collect();
            let numbered_names = NodeName::numbered_namesakes(model_names.values().cloned());
            if let Some(numbered_name) = model_names
                .keys()
                .zip(numbered_names)
                .find_map(|(bus, name)| (**bus == self.device.bus).then_some(name))
            {
                self.name = numbered_name;
            }
        }
        NodeAction::None
    }

    fn subscription(
        &self,
        input: HardwareInput<'_>,
        config: &Config,
    ) -> Subscription<GpuCardMessage> {
        let runtime_power = source_subscription(GpuRuntimePowerSource {
            pci_bus_id: self.device.bus.clone(),
        })
        .map(GpuCardMessage::RuntimePower);
        let snapshot_readers = self.liveness_among(self.indicators.keys().copied(), &self.state);
        let snapshot = match self.device.awake_handle() {
            Some(gpu_handle) if snapshot_readers != Liveness::Closed => {
                source_subscription(GpuSnapshotSource {
                    gpu_handle: gpu_handle.clone(),
                })
                .map(GpuCardMessage::Snapshot)
            }
            Some(_) | None => Subscription::none(),
        };
        Subscription::batch([
            runtime_power,
            snapshot,
            self.indicator_subscriptions(self.child_input(input), &self.state, config),
        ])
    }
}
