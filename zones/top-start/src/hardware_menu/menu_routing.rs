use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row, Space},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CascadeGroup, DrawPlacement, KeyedGroupMessage, Liveness, NodeAction, NodeStateMessage,
    PanelNode, panel_node::PanelNode as IndexedNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    menu_handles::{menu_group_keys::HardwareGroupKey, node_key::NodeKey},
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::pci_gpu_samples::GpuDiscoverySource,
    host_machine_identity::udev_hardware_identity::{HostHardware, HostHardwareSource},
};
use sottomano_toml_config::Config;

use super::{
    HardwareInput, HardwareMenu, compute_group::ComputeMessage, gpu_group::GpuMessage,
    memory_board_group::MemoryBoardMessage, power_group::PowerMessage,
};

#[derive(Debug, Clone)]
pub enum HardwareMenuMessage {
    HostHardware(Box<Result<HostHardware, <HostHardwareSource as Source>::SourceError>>),
    Compute(ComputeMessage),
    MemoryBoard(MemoryBoardMessage),
    Gpu(GpuMessage),
    Power(PowerMessage),
    Shared(NodeStateMessage),
}

impl From<KeyedGroupMessage<HardwareGroupKey, ComputeMessage>> for HardwareMenuMessage {
    fn from(keyed: KeyedGroupMessage<HardwareGroupKey, ComputeMessage>) -> Self {
        HardwareMenuMessage::Compute(keyed.message)
    }
}

impl TryFrom<HardwareMenuMessage> for ComputeMessage {
    type Error = HardwareMenuMessage;

    fn try_from(message: HardwareMenuMessage) -> Result<Self, HardwareMenuMessage> {
        match message {
            HardwareMenuMessage::Compute(message) => Ok(message),
            other => Err(other),
        }
    }
}

impl From<KeyedGroupMessage<HardwareGroupKey, MemoryBoardMessage>> for HardwareMenuMessage {
    fn from(keyed: KeyedGroupMessage<HardwareGroupKey, MemoryBoardMessage>) -> Self {
        HardwareMenuMessage::MemoryBoard(keyed.message)
    }
}

impl TryFrom<HardwareMenuMessage> for MemoryBoardMessage {
    type Error = HardwareMenuMessage;

    fn try_from(message: HardwareMenuMessage) -> Result<Self, HardwareMenuMessage> {
        match message {
            HardwareMenuMessage::MemoryBoard(message) => Ok(message),
            other => Err(other),
        }
    }
}

impl From<KeyedGroupMessage<HardwareGroupKey, PowerMessage>> for HardwareMenuMessage {
    fn from(keyed: KeyedGroupMessage<HardwareGroupKey, PowerMessage>) -> Self {
        HardwareMenuMessage::Power(keyed.message)
    }
}

impl TryFrom<HardwareMenuMessage> for PowerMessage {
    type Error = HardwareMenuMessage;

    fn try_from(message: HardwareMenuMessage) -> Result<Self, HardwareMenuMessage> {
        match message {
            HardwareMenuMessage::Power(message) => Ok(message),
            other => Err(other),
        }
    }
}

impl PanelNode for HardwareMenu {
    type Message = HardwareMenuMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        (): (),
        (): (),
    ) -> Element<'node, HardwareMenuMessage> {
        let groups = self.group_views(self.input(), config, clock, placement);
        match placement {
            DrawPlacement::PanelItem => Row::with_children(groups).into(),
            DrawPlacement::IndicatorRow(_) | DrawPlacement::GroupRow(_) => {
                Column::with_children(groups).into()
            }
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: HardwareMenuMessage,
        config: &Config,
        clock: Clock,
        (): (),
    ) -> NodeAction<HardwareMenuMessage> {
        let group_key = match &message {
            HardwareMenuMessage::Compute(_) => HardwareGroupKey::Compute,
            HardwareMenuMessage::MemoryBoard(_) => HardwareGroupKey::MemoryBoard,
            HardwareMenuMessage::Power(_) => HardwareGroupKey::Power,
            HardwareMenuMessage::Gpu(GpuMessage::Instance(bus, _message)) => {
                HardwareGroupKey::Gpu(bus.clone())
            }
            HardwareMenuMessage::Gpu(GpuMessage::Discovered(delivery)) => {
                self.gpu_discovery.receive(delivery.clone(), clock);
                return self.reconcile_gpu_cards(config, clock);
            }
            HardwareMenuMessage::HostHardware(delivery) => {
                self.host_hardware.receive(delivery.as_ref().clone(), clock);
                let input = HardwareInput {
                    host_hardware: &self.host_hardware,
                    gpu_discovery: &self.gpu_discovery,
                };
                return Self::change_groups(
                    &mut self.groups,
                    |_key| true,
                    |key, group| group.menu_reading_changed(key, input, config, clock),
                );
            }
            HardwareMenuMessage::Shared(shared) => {
                self.system_bus.adopt(shared);
                self.stored.update(shared);
                let input = HardwareInput {
                    host_hardware: &self.host_hardware,
                    gpu_discovery: &self.gpu_discovery,
                };
                return Self::change_groups(
                    &mut self.groups,
                    |_key| true,
                    |key, group| group.state_changed(key, shared.clone(), input, config, clock),
                );
            }
        };
        let input = HardwareInput {
            host_hardware: &self.host_hardware,
            gpu_discovery: &self.gpu_discovery,
        };
        match self.groups.get_mut(&group_key) {
            Some(group) => group.update(group_key, message, input, config, clock),
            None => NodeAction::None,
        }
    }

    fn subscription(&self, config: &Config, (): ()) -> Subscription<HardwareMenuMessage> {
        let host_hardware = self
            .groups
            .values()
            .map(|group| group.menu_reading_liveness())
            .fold(Liveness::Closed, Liveness::min);
        let host_hardware = match host_hardware {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .system_bus
                .subscription(|system_bus| source_subscription(HostHardwareSource { system_bus }))
                .map(|delivery| HardwareMenuMessage::HostHardware(Box::new(delivery))),
        };
        Subscription::batch([
            host_hardware,
            source_subscription(GpuDiscoverySource)
                .map(|delivery| HardwareMenuMessage::Gpu(GpuMessage::Discovered(delivery))),
            self.group_subscriptions(self.input(), config),
        ])
    }
}

impl HardwareMenu {
    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, HardwareMenuMessage>> {
        self.group_cascades(self.input(), config, clock, layout, open_submenus)
    }
}
