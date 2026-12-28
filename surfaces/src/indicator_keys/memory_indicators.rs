use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::{
        memory_growth_trend::MemoryGrowthSource, memory_stall_pressure::MemoryStallPressureSource,
        memory_usage::MemorySource, swap_paging_activity::SwapActivitySource,
    },
};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MemoryIndicatorKey {
    MemoryUsage,
    MemoryGrowth,
    StallPressure,
    SwapPaging,
    MemorySlot { bank_title: String },
    ModuleTemperature { bus_address: String },
}

impl Display for MemoryIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self {
            MemoryIndicatorKey::MemoryUsage => formatter.write_str(MemorySource::NAME),
            MemoryIndicatorKey::MemoryGrowth => formatter.write_str(MemoryGrowthSource::NAME),
            MemoryIndicatorKey::StallPressure => {
                formatter.write_str(MemoryStallPressureSource::NAME)
            }
            MemoryIndicatorKey::SwapPaging => formatter.write_str(SwapActivitySource::NAME),
            MemoryIndicatorKey::MemorySlot { bank_title } => formatter.write_str(bank_title),
            MemoryIndicatorKey::ModuleTemperature { bus_address } => {
                write!(formatter, "Module {bus_address}")
            }
        }
    }
}
