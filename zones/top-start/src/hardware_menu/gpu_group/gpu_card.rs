use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildEntry, ChildNodes, DrawPlacement, GroupHeadline, GroupState, KeyedChildEvent,
    Liveness, NodeAction, NodeGestures, NodeStateMessage, panel_node::PanelNode,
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
    indicator_group_key::{IndicatorGroupKey, NodeName},
    indicator_keys::gpu_indicators::GpuIndicatorKey,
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

pub struct GpuCard {
    pub name: NodeName,
    pub device: GpuDevice,
    pub indicators: ChildNodes<GpuCard>,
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
    type Output = ChildEntry<GpuCard>;

    fn index(&self, key: GpuIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for GpuCard {
    type ChildKey = GpuIndicatorKey;
    type Child = ChildEntry<GpuCard>;
    type ChildMessage = GpuIndicatorMessage;
    type ChildInput<'parent> = GpuInput<'parent>;
    type Message = GpuCardMessage;

    fn child_keys(&self) -> impl Iterator<Item = GpuIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for GpuCard {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.name.fmt(formatter)
    }
}

pub fn gpu_indicators(state: &GroupState) -> ChildNodes<GpuCard> {
    ChildNodes::default()
        .quiet(state, GpuIndicatorKey::GpuLoad, GpuLoad::default())
        .quiet(
            state,
            GpuIndicatorKey::GpuCoreClock,
            GpuCoreClock::default(),
        )
        .quiet(
            state,
            GpuIndicatorKey::GpuMemoryUse,
            GpuMemoryUse::default(),
        )
        .toasting(
            state,
            GpuIndicatorKey::GpuTemperature,
            AlertWatch::Watched,
            GpuTemperature::default(),
        )
        .quiet(state, GpuIndicatorKey::GpuPower, GpuPower::default())
}

impl GpuCard {
    #[must_use]
    pub fn new(group_key: IndicatorGroupKey, device: GpuDevice) -> Self {
        let state = GroupState::from(group_key);
        Self {
            name: NodeName::Named(device.model.names.preferred_name().to_owned().into()),
            device,
            indicators: gpu_indicators(&state),
            state,
        }
    }

    fn input<'card>(
        &'card self,
        discovery: &'card LatestSourceValue<GpuDiscoverySource>,
    ) -> GpuInput<'card> {
        GpuInput {
            device: &self.device,
            discovery,
            group_state: &self.state,
        }
    }

    pub fn rows_view<'node>(
        &'node self,
        discovery: &'node LatestSourceValue<GpuDiscoverySource>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, GpuCardMessage>> {
        self.indicators
            .menu_rows(self.input(discovery), &self.state, config, clock, layout)
    }

    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        discovery: &'node LatestSourceValue<GpuDiscoverySource>,
    ) -> Element<'node, GpuCardMessage> {
        let input = self.input(discovery);
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::CubeTransparent(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: self
                    .indicators
                    .value(GpuIndicatorKey::GpuLoad, input, config, clock),
                gestures: NodeGestures::default(),
            },
            input,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    pub fn update(
        &mut self,
        message: GpuCardMessage,
        discovery: &LatestSourceValue<GpuDiscoverySource>,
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
                    discovery,
                    group_state: &self.state,
                };
                [
                    GpuIndicatorKey::GpuMemoryUse,
                    GpuIndicatorKey::GpuTemperature,
                ]
                .into_iter()
                .map(|key| self.indicators.reading_changed(key, input, config, clock))
                .collect()
            }
            GpuCardMessage::Indicator(KeyedChildEvent { key, event }) => {
                let input = GpuInput {
                    device: &self.device,
                    discovery,
                    group_state: &self.state,
                };
                self.indicators
                    .update(key, event, input, &self.state, config, clock)
            }
            GpuCardMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(
        &self,
        bus: &PciBusId,
        discovery: &LatestSourceValue<GpuDiscoverySource>,
        config: &Config,
    ) -> Subscription<GpuCardMessage> {
        let runtime_power = source_subscription(GpuRuntimePowerSource {
            pci_bus_id: bus.clone(),
        })
        .map(GpuCardMessage::RuntimePower);
        let snapshot_readers = self
            .indicators
            .liveness_among(self.indicators.entries.keys().copied(), &self.state);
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
            self.indicators
                .subscription(self.input(discovery), &self.state, config),
        ])
    }

    pub fn card(
        &self,
        discovery: &LatestSourceValue<GpuDiscoverySource>,
        row: &NodeName,
        config: &Config,
        clock: Clock,
    ) -> CardOffer {
        let headline = NodeName::Named(GpuIndicatorKey::GpuLoad.to_string().into());
        self.indicators.named_card(
            self.state.headline_row(row, &headline),
            self.input(discovery),
            config,
            clock,
        )
    }
}
