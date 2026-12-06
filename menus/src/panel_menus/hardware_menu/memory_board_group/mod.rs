use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
};

use self::{
    memory_growth::MemoryGrowthTrend, memory_usage::MemoryUsage, stall_pressure::StallPressure,
    swap_activity::SwapPaging,
};
use crate::group_indicators::{
    indicator_drawing::NodeIcon,
    panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
};

mod memory_growth;
mod memory_handle_alerts;
mod memory_slot;
mod memory_usage;
mod module_temperature;
mod stall_pressure;
mod swap_activity;

use iced::{Subscription, Task};
use sottomano_surfaces::background_runtime::{
    background_work::snapshot_subscription, clock::Clock,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    cpu_memory_compute::{
        memory_growth_trend::MemoryGrowth,
        memory_module_temperatures::MemoryModuleTemperatures,
        memory_stall_pressure::MemoryStallPressure,
        memory_usage::{Memory, MemoryProcesses},
        swap_paging_activity::{SwapActivity, SwappedProcesses},
    },
    host_machine_identity::udev_hardware_identity::HostHardware,
};
use sottomano_toml_config::{
    Config, panel_menus::hardware_menu::memory_growth_trend::MemoryGrowthTrendConfig,
};

use crate::group_indicators::subscribed_snapshot::SubscribedSnapshot;

#[derive(Debug, Clone, Copy)]
pub enum MemoryBoardInteraction {}

#[derive(Default)]
pub struct MemoryBoardGroup {
    memory: SubscribedSnapshot<Memory>,
    memory_growth: SubscribedSnapshot<MemoryGrowth>,
    stall_pressure: SubscribedSnapshot<MemoryStallPressure>,
    swap_activity: SubscribedSnapshot<SwapActivity>,
    hardware: SubscribedSnapshot<HostHardware>,
    module_temperatures: SubscribedSnapshot<MemoryModuleTemperatures>,
    memory_processes: SubscribedSnapshot<MemoryProcesses>,
    swapped_processes: SubscribedSnapshot<SwappedProcesses>,
}

#[derive(Debug)]
pub enum MemoryBoardMessage {
    Hardware(Box<SnapshotDelivery<HostHardware>>),
    Memory(SnapshotDelivery<Memory>),
    MemoryGrowth(SnapshotDelivery<MemoryGrowth>),
    StallPressure(SnapshotDelivery<MemoryStallPressure>),
    SwapActivity(SnapshotDelivery<SwapActivity>),
    ModuleTemperatures(SnapshotDelivery<MemoryModuleTemperatures>),
    MemoryProcessesFetched(SnapshotDelivery<MemoryProcesses>),
    SwappedProcessesFetched(SnapshotDelivery<SwappedProcesses>),
}

impl MemoryBoardGroup {
    pub fn subscription(
        growth_trend_config: &MemoryGrowthTrendConfig,
    ) -> Subscription<MemoryBoardMessage> {
        Subscription::batch([
            snapshot_subscription::<Memory>(()).map(MemoryBoardMessage::Memory),
            snapshot_subscription::<MemoryGrowth>(growth_trend_config.clone())
                .map(MemoryBoardMessage::MemoryGrowth),
            snapshot_subscription::<MemoryStallPressure>(()).map(MemoryBoardMessage::StallPressure),
            snapshot_subscription::<SwapActivity>(()).map(MemoryBoardMessage::SwapActivity),
            snapshot_subscription::<MemoryModuleTemperatures>(())
                .map(MemoryBoardMessage::ModuleTemperatures),
        ])
    }

    pub fn update(
        &mut self,
        message: MemoryBoardMessage,
        clock: Clock,
    ) -> Task<MemoryBoardMessage> {
        match message {
            MemoryBoardMessage::Hardware(delivery) => {
                self.hardware.receive(*delivery, clock);
            }
            MemoryBoardMessage::Memory(sample) => self.memory.receive(sample, clock),
            MemoryBoardMessage::MemoryGrowth(sample) => self.memory_growth.receive(sample, clock),
            MemoryBoardMessage::StallPressure(sample) => {
                self.stall_pressure.receive(sample, clock);
            }
            MemoryBoardMessage::SwapActivity(sample) => self.swap_activity.receive(sample, clock),
            MemoryBoardMessage::ModuleTemperatures(sample) => {
                self.module_temperatures.receive(sample, clock);
            }
            MemoryBoardMessage::MemoryProcessesFetched(fetched) => {
                self.memory_processes.receive(fetched, clock);
            }
            MemoryBoardMessage::SwappedProcessesFetched(fetched) => {
                self.swapped_processes.receive(fetched, clock);
            }
        }
        Task::none()
    }

    pub fn interact(&mut self, interaction: MemoryBoardInteraction) -> Task<MemoryBoardMessage> {
        match interaction {}
    }
}

impl<'model> PanelNode<'model> for &'model MemoryBoardGroup {
    type Message = MemoryBoardMessage;
    type Interaction = MemoryBoardInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::MemoryBoard.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Database(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let memory_board = *self;
        [
            ErasedIndicator(MemoryUsage { memory_board }).into(),
            ErasedIndicator(MemoryGrowthTrend { memory_board }).into(),
            ErasedIndicator(StallPressure { memory_board }).into(),
            ErasedIndicator(SwapPaging { memory_board }).into(),
        ]
        .into_iter()
        .chain(
            memory_board
                .memory_slots()
                .into_iter()
                .map(|slot| ErasedIndicator(slot).into()),
        )
        .chain(
            memory_board
                .module_temperatures()
                .into_iter()
                .map(|module| ErasedIndicator(module).into()),
        )
        .collect()
    }
}

impl<'model> IndicatorGroup<'model> for &'model MemoryBoardGroup {
    type Headline = ErasedIndicator<MemoryUsage<'model>>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::MemoryBoard)
    }

    fn headline(&self) -> ErasedIndicator<MemoryUsage<'model>> {
        ErasedIndicator(MemoryUsage { memory_board: self })
    }
}
