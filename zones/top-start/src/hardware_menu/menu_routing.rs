use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    GroupNode, KeyedGroupMessage, ListedGroup, Liveness, MenuNode, NodeAction, NodeStateMessage,
    change_groups, panel_node::PanelNode, share_state_change,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::menu_group_keys::HardwareGroupKey,
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::pci_gpu_samples::GpuDiscoverySource,
    gamepad_steer_properties::ConnectedControllersSource,
    host_machine_identity::udev_hardware_identity::{HostHardware, HostHardwareSource},
};
use sottomano_toml_config::Config;

use super::{
    HardwareInput, HardwareMenu, compute_group::ComputeMessage, gpu_group::GpuMessage,
    memory_board_group::MemoryBoardMessage, power_group::PowerMessage,
};
use crate::{
    TopStartZone,
    hardware_menu::gpu_group::gpu_card::{GpuCard, gpu_indicators},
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

impl MenuNode for HardwareMenu {
    type Zone = TopStartZone;

    fn discovered_groups() -> Vec<ListedGroup> {
        vec![
            ListedGroup::discovered::<GpuCard>(
                IndicatorGroupFamily::Gpu,
                GpuCard::discovered_glyph(),
                &gpu_indicators(),
            )
            .with_discovered(GpuCard::discovered_indicators()),
        ]
    }

    fn child_input<'node>(
        &'node self,
        _connected_controllers: &'node LatestSourceValue<ConnectedControllersSource>,
        _config: &'node Config,
    ) -> Self::ChildInput<'node> {
        self.input()
    }

    fn update(
        &mut self,
        message: HardwareMenuMessage,
        _connected_controllers: &LatestSourceValue<ConnectedControllersSource>,
        config: &Config,
        clock: Clock,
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
                return change_groups(&mut self.groups, |key, group| {
                    group.menu_reading_changed(key, input, config, clock)
                });
            }
            HardwareMenuMessage::Shared(shared) => {
                self.system_bus.adopt(shared);
                self.stored.update(shared);
                let input = HardwareInput {
                    host_hardware: &self.host_hardware,
                    gpu_discovery: &self.gpu_discovery,
                };
                return share_state_change(&mut self.groups, shared, input, config, clock);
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

    fn subscription<'node>(
        &'node self,
        _connected_controllers: &'node LatestSourceValue<ConnectedControllersSource>,
        config: &'node Config,
    ) -> Subscription<HardwareMenuMessage> {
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
