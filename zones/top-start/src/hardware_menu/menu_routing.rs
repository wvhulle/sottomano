use corredo::popovers::MenuRowLayout;
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CascadeGroup, DrawPlacement, Liveness, NodeAction, NodeStateMessage, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    menu_handles::{menu_group_keys::HardwareGroupKey, node_key::NodeKey},
};
use sottomano_system_readings::{
    Source,
    host_machine_identity::udev_hardware_identity::{HostHardware, HostHardwareSource},
};
use sottomano_toml_config::Config;

use super::{
    HardwareMenu, compute_group::ComputeMessage, gpu_group::GpuMessage,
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

impl From<ComputeMessage> for HardwareMenuMessage {
    fn from(message: ComputeMessage) -> Self {
        HardwareMenuMessage::Compute(message)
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

impl From<MemoryBoardMessage> for HardwareMenuMessage {
    fn from(message: MemoryBoardMessage) -> Self {
        HardwareMenuMessage::MemoryBoard(message)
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

impl From<PowerMessage> for HardwareMenuMessage {
    fn from(message: PowerMessage) -> Self {
        HardwareMenuMessage::Power(message)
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
        self.groups
            .view(&self.host_hardware, config, clock, placement)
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
            HardwareMenuMessage::Gpu(_) => HardwareGroupKey::Gpu,
            HardwareMenuMessage::Power(_) => HardwareGroupKey::Power,
            HardwareMenuMessage::HostHardware(delivery) => {
                self.host_hardware.receive(delivery.as_ref().clone(), clock);
                return self
                    .groups
                    .menu_reading_changed(&self.host_hardware, config, clock);
            }
            HardwareMenuMessage::Shared(shared) => {
                self.system_bus.adopt(shared);
                return self
                    .groups
                    .state_changed(shared, &self.host_hardware, config, clock);
            }
        };
        self.groups[group_key].update(message, &self.host_hardware, config, clock)
    }

    fn subscription(&self, config: &Config, (): ()) -> Subscription<HardwareMenuMessage> {
        let host_hardware = match self.groups.menu_reading_liveness() {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .system_bus
                .subscription(|system_bus| source_subscription(HostHardwareSource { system_bus }))
                .map(|delivery| HardwareMenuMessage::HostHardware(Box::new(delivery))),
        };
        Subscription::batch([
            host_hardware,
            self.groups.subscription(&self.host_hardware, config),
        ])
    }
}

impl HardwareMenu {
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, HardwareMenuMessage>> {
        self.groups
            .cascade_groups(&self.host_hardware, config, clock, layout, open_submenus)
    }
}
