use sottomano_panel_nodes::group_indicators::node_tree::{KeyedChildEvent, NodeStateMessage};
use sottomano_surfaces::indicator_keys::memory_indicators::MemoryIndicatorKey;
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::{
        memory_growth_trend::{MemoryGrowth, MemoryGrowthSource},
        memory_module_temperatures::{MemoryModuleTemperatures, MemoryModuleTemperaturesSource},
        memory_stall_pressure::{MemoryStallPressure, MemoryStallPressureSource},
        memory_usage::{Memory, MemoryProcesses, MemoryProcessesSource, MemorySource},
        swap_paging_activity::{
            SwapActivity, SwapActivitySource, SwappedProcesses, SwappedProcessesSource,
        },
    },
};

#[derive(Debug, Clone)]
pub enum MemoryBoardMessage {
    HardwareRenewed,
    ModuleTemperatures(
        Result<MemoryModuleTemperatures, <MemoryModuleTemperaturesSource as Source>::SourceError>,
    ),
    Indicator(KeyedChildEvent<MemoryIndicatorKey, MemoryIndicatorMessage>),
    State(NodeStateMessage),
}

#[derive(Debug, Clone)]
pub enum MemoryIndicatorMessage {
    Memory(Result<Memory, <MemorySource as Source>::SourceError>),
    MemoryProcesses(Result<MemoryProcesses, <MemoryProcessesSource as Source>::SourceError>),
    Growth(Result<MemoryGrowth, <MemoryGrowthSource as Source>::SourceError>),
    StallPressure(Result<MemoryStallPressure, <MemoryStallPressureSource as Source>::SourceError>),
    SwapActivity(Result<SwapActivity, <SwapActivitySource as Source>::SourceError>),
    SwappedProcesses(Result<SwappedProcesses, <SwappedProcessesSource as Source>::SourceError>),
}

impl From<KeyedChildEvent<MemoryIndicatorKey, MemoryIndicatorMessage>> for MemoryBoardMessage {
    fn from(event: KeyedChildEvent<MemoryIndicatorKey, MemoryIndicatorMessage>) -> Self {
        MemoryBoardMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for MemoryBoardMessage {
    fn from(message: NodeStateMessage) -> Self {
        MemoryBoardMessage::State(message)
    }
}
