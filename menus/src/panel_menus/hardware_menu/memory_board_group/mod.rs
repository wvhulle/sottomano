use iced::Element;
use sottomano_surfaces::{
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_system_readings::SnapshotSource;

use self::{
    memory_growth_row::MemoryGrowthRow, memory_slot_row::MemorySlotRow,
    memory_usage_row::MemoryUsageRow, module_temperature_row::ModuleTemperatureRow,
    stall_pressure_row::StallPressureRow, swap_activity_row::SwapActivityRow,
};
use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
            source_node::SourceNode,
        },
    },
    group_menus::group_menu_state::GroupMenuState,
};
mod memory_board_rows;
mod memory_growth_row;
mod memory_slot_row;
mod memory_usage_row;
mod module_temperature_row;
mod stall_pressure_row;
mod swap_activity_row;

use iced::{Subscription, Task};
use sottomano_surfaces::background_runtime::{
    background_work::{first_delivery, snapshot_subscription},
    clock::Clock,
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

use crate::{
    group_indicators::subscribed_snapshot::SubscribedSnapshot,
    panel_menus::menu_routing::PanelMenusMessage,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryBoardSource {
    Memory,
    Growth,
    Pressure,
    Swap,
    ModuleTemperatures,
}

#[derive(Debug, Clone, Copy)]
pub enum MemoryBoardInteraction {
    Refresh(MemoryBoardSource),
}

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

fn memory_processes_card_sources(_: &Config) -> Subscription<PanelMenusMessage> {
    snapshot_subscription::<MemoryProcesses>(())
        .map(MemoryBoardMessage::MemoryProcessesFetched)
        .map(PanelMenusMessage::from)
}

fn swapped_processes_card_sources(_: &Config) -> Subscription<PanelMenusMessage> {
    snapshot_subscription::<SwappedProcesses>(())
        .map(MemoryBoardMessage::SwappedProcessesFetched)
        .map(PanelMenusMessage::from)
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

    pub fn interact(
        &mut self,
        interaction: MemoryBoardInteraction,
        config: &Config,
    ) -> Task<MemoryBoardMessage> {
        match interaction {
            MemoryBoardInteraction::Refresh(source) => Self::refresh(
                source,
                &config.panel_menus.hardware.memory_board.growth_trend,
            ),
        }
    }

    fn refresh(
        source: MemoryBoardSource,
        growth_trend_config: &MemoryGrowthTrendConfig,
    ) -> Task<MemoryBoardMessage> {
        match source {
            MemoryBoardSource::Memory => {
                first_delivery::<Memory>(()).map(MemoryBoardMessage::Memory)
            }
            MemoryBoardSource::Growth => {
                first_delivery::<MemoryGrowth>(growth_trend_config.clone())
                    .map(MemoryBoardMessage::MemoryGrowth)
            }
            MemoryBoardSource::Pressure => {
                first_delivery::<MemoryStallPressure>(()).map(MemoryBoardMessage::StallPressure)
            }
            MemoryBoardSource::Swap => {
                first_delivery::<SwapActivity>(()).map(MemoryBoardMessage::SwapActivity)
            }
            MemoryBoardSource::ModuleTemperatures => first_delivery::<MemoryModuleTemperatures>(())
                .map(MemoryBoardMessage::ModuleTemperatures),
        }
    }
}

#[derive(Clone, Copy)]
pub struct MemoryBoardGroupNode<'model> {
    pub memory_board: &'model MemoryBoardGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> MemoryBoardGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::MemoryBoard)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::MemoryBoard.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::sole(
            IndicatorGroupFamily::MemoryBoard,
            self.memory_board
                .memory_usage_headline(self.config.calendar.locale),
        )
    }
}

impl<'model> PanelNode<'model> for MemoryBoardGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, _clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let memory_board = self.memory_board;
        let locale = self.config.calendar.locale;
        let headline_card_sources: Vec<BoxedNode<'model>> =
            match self.node_states.hovered_headline(&self.identity()) {
                NodeOpening::Opened => vec![Box::new(SourceNode {
                    key: NodeKey::Source {
                        owner: Box::new(self.key()),
                        source: MemoryProcesses::NAME,
                    },
                    liveness: Liveness::Pinned,
                    subscribe: move || memory_processes_card_sources(group.config),
                }) as BoxedNode<'model>],
                NodeOpening::Closed => Vec::new(),
            };
        memory_board
            .memory_usage_rows(locale)
            .into_iter()
            .map(|indicator| Box::new(MemoryUsageRow { group, indicator }) as BoxedNode<'model>)
            .chain(
                memory_board
                    .memory_growth_rows(locale)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(MemoryGrowthRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                memory_board
                    .stall_pressure_rows(locale)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(StallPressureRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                memory_board
                    .swap_activity_rows(locale)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(SwapActivityRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                memory_board
                    .memory_slot_rows(locale)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(MemorySlotRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                memory_board
                    .module_temperature_rows()
                    .into_iter()
                    .map(|indicator| {
                        Box::new(ModuleTemperatureRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(headline_card_sources)
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
