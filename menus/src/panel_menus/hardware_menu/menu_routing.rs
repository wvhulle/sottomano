use iced::Subscription;
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::{
    host_machine_identity::udev_hardware_identity::HostHardware,
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
};
use sottomano_toml_config::Config;

use super::{
    HardwareMenu,
    compute_group::{ComputeInteraction, ComputeMessage},
    gpu_group::{GpuInteraction, GpuMessage},
    memory_board_group::{MemoryBoardGroup, MemoryBoardInteraction, MemoryBoardMessage},
    power_group::{PowerBusRequest, PowerGroup, PowerInteraction, PowerMessage},
};
use crate::{
    group_indicators::indicator_group_interaction::IndicatorGroupInteraction,
    group_menus::group_source_demand::GroupSourceDemand,
    panel_menus::{
        menu_routing::{PanelMenusInteraction, PanelMenusMessage},
        menu_update::MenuUpdate,
    },
};

#[derive(Debug)]
pub enum HardwareMenuMessage {
    Compute(ComputeMessage),
    MemoryBoard(MemoryBoardMessage),
    Gpu(GpuMessage),
    Power(PowerMessage),
}

#[derive(Debug, Clone)]
pub enum HardwareMenuInteraction {
    Compute(ComputeInteraction),
    MemoryBoard(MemoryBoardInteraction),
    Gpu(GpuInteraction),
    Power(PowerInteraction),
}

impl HardwareMenu {
    pub fn update(
        &mut self,
        message: HardwareMenuMessage,
        clock: Clock,
        config: &Config,
    ) -> MenuUpdate<HardwareMenuMessage> {
        match message {
            HardwareMenuMessage::Compute(delivery) => {
                MenuUpdate::from(self.compute_group.update(delivery, clock))
                    .map(HardwareMenuMessage::Compute)
            }
            HardwareMenuMessage::MemoryBoard(delivery) => {
                MenuUpdate::from(self.memory_board_group.update(delivery, clock))
                    .map(HardwareMenuMessage::MemoryBoard)
            }
            HardwareMenuMessage::Gpu(delivery) => {
                MenuUpdate::from(self.gpu_group.update(delivery, clock))
                    .map(HardwareMenuMessage::Gpu)
            }
            HardwareMenuMessage::Power(delivery) => MenuUpdate::from(self.power_group.update(
                delivery,
                clock,
                &config.panel_menus.hardware.power.sounds,
            ))
            .map(HardwareMenuMessage::Power),
        }
    }

    pub fn interact(
        &mut self,
        interaction: HardwareMenuInteraction,
        config: &Config,
        clock: Clock,
    ) -> MenuUpdate<HardwareMenuMessage> {
        match interaction {
            HardwareMenuInteraction::Compute(interaction) => {
                MenuUpdate::from(self.compute_group.interact(interaction, config, clock))
                    .map(HardwareMenuMessage::Compute)
            }
            HardwareMenuInteraction::MemoryBoard(interaction) => {
                MenuUpdate::from(self.memory_board_group.interact(interaction, config, clock))
                    .map(HardwareMenuMessage::MemoryBoard)
            }
            HardwareMenuInteraction::Gpu(interaction) => {
                MenuUpdate::from(self.gpu_group.interact(interaction, config, clock))
                    .map(HardwareMenuMessage::Gpu)
            }
            HardwareMenuInteraction::Power(interaction) => {
                MenuUpdate::from(self.power_group.interact(interaction, config, clock))
                    .map(HardwareMenuMessage::Power)
            }
        }
    }

    pub fn subscription(
        &self,
        config: &Config,
        source_demand: impl Fn(IndicatorGroupFamily) -> GroupSourceDemand,
    ) -> Subscription<HardwareMenuMessage> {
        Subscription::batch([
            self.compute_group
                .subscription(
                    &config.panel_menus.hardware.compute.temperature_sensors,
                    source_demand(IndicatorGroupFamily::Compute),
                )
                .map(HardwareMenuMessage::Compute),
            MemoryBoardGroup::subscription(&config.panel_menus.hardware.memory_board.growth_trend)
                .map(HardwareMenuMessage::MemoryBoard),
            self.gpu_group.subscription().map(HardwareMenuMessage::Gpu),
        ])
    }

    pub fn bus_subscription(&self, buses: &DesktopBuses) -> Subscription<HardwareMenuMessage> {
        Subscription::batch([
            PowerGroup::subscription(buses).map(HardwareMenuMessage::Power),
            snapshot_subscription::<HostHardware>(buses.clone())
                .map(|delivery| ComputeMessage::HostHardware(Box::new(delivery)))
                .map(HardwareMenuMessage::Compute),
            snapshot_subscription::<HostHardware>(buses.clone())
                .map(|delivery| MemoryBoardMessage::Hardware(Box::new(delivery)))
                .map(HardwareMenuMessage::MemoryBoard),
        ])
    }
}

#[derive(Debug, Clone, Copy)]
pub enum HardwareMenuBusRequest {
    Power(PowerBusRequest),
}

impl TryFrom<HardwareMenuInteraction> for HardwareMenuBusRequest {
    type Error = HardwareMenuInteraction;

    fn try_from(interaction: HardwareMenuInteraction) -> Result<Self, Self::Error> {
        match interaction {
            HardwareMenuInteraction::Power(PowerInteraction::OnBuses(request)) => {
                Ok(Self::Power(request))
            }
            local => Err(local),
        }
    }
}

impl HardwareMenu {
    pub fn on_buses(
        &mut self,
        request: HardwareMenuBusRequest,
        buses: &DesktopBuses,
        config: &Config,
        clock: Clock,
    ) -> MenuUpdate<HardwareMenuMessage> {
        match request {
            HardwareMenuBusRequest::Power(request) => {
                MenuUpdate::from(self.power_group.on_buses(request, config, buses, clock))
                    .map(HardwareMenuMessage::Power)
            }
        }
    }
}

impl From<HardwareMenuInteraction> for IndicatorGroupInteraction {
    fn from(interaction: HardwareMenuInteraction) -> Self {
        IndicatorGroupInteraction::from(PanelMenusInteraction::Hardware(interaction))
    }
}

impl From<ComputeInteraction> for IndicatorGroupInteraction {
    fn from(interaction: ComputeInteraction) -> Self {
        IndicatorGroupInteraction::from(HardwareMenuInteraction::Compute(interaction))
    }
}

impl From<MemoryBoardInteraction> for IndicatorGroupInteraction {
    fn from(interaction: MemoryBoardInteraction) -> Self {
        IndicatorGroupInteraction::from(HardwareMenuInteraction::MemoryBoard(interaction))
    }
}

impl From<GpuInteraction> for IndicatorGroupInteraction {
    fn from(interaction: GpuInteraction) -> Self {
        IndicatorGroupInteraction::from(HardwareMenuInteraction::Gpu(interaction))
    }
}

impl From<PowerInteraction> for IndicatorGroupInteraction {
    fn from(interaction: PowerInteraction) -> Self {
        IndicatorGroupInteraction::from(HardwareMenuInteraction::Power(interaction))
    }
}

impl From<ComputeMessage> for PanelMenusMessage {
    fn from(message: ComputeMessage) -> Self {
        PanelMenusMessage::Hardware(HardwareMenuMessage::Compute(message))
    }
}

impl From<MemoryBoardMessage> for PanelMenusMessage {
    fn from(message: MemoryBoardMessage) -> Self {
        PanelMenusMessage::Hardware(HardwareMenuMessage::MemoryBoard(message))
    }
}

impl From<GpuMessage> for PanelMenusMessage {
    fn from(message: GpuMessage) -> Self {
        PanelMenusMessage::Hardware(HardwareMenuMessage::Gpu(message))
    }
}

impl From<PowerMessage> for PanelMenusMessage {
    fn from(message: PowerMessage) -> Self {
        PanelMenusMessage::Hardware(HardwareMenuMessage::Power(message))
    }
}
