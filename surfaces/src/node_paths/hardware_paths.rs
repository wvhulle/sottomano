use serde::{Deserialize, Serialize};
use sottomano_system_readings::cpu_memory_compute::pci_gpu_samples::PciBusId;

use super::{IndicatorPath, PlacedChild};
use crate::{
    indicator_keys::{
        child_identity::ChildIdentity, compute_indicators::ComputeIndicatorKey,
        gpu_indicators::GpuIndicatorKey, memory_indicators::MemoryIndicatorKey,
        power_indicators::PowerIndicatorKey,
    },
    menu_handles::menu_group_keys::HardwareGroupKey,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HardwareIndicatorPath {
    Power(PowerIndicatorKey),
    Compute(ComputeIndicatorKey),
    MemoryBoard(MemoryIndicatorKey),
    Gpu(PciBusId, GpuIndicatorKey),
}

impl From<&HardwareIndicatorPath> for HardwareGroupKey {
    fn from(path: &HardwareIndicatorPath) -> Self {
        match path {
            HardwareIndicatorPath::Power(_) => HardwareGroupKey::Power,
            HardwareIndicatorPath::Compute(_) => HardwareGroupKey::Compute,
            HardwareIndicatorPath::MemoryBoard(_) => HardwareGroupKey::MemoryBoard,
            HardwareIndicatorPath::Gpu(bus, _) => HardwareGroupKey::Gpu(bus.clone()),
        }
    }
}

impl<'path> From<&'path HardwareIndicatorPath> for &'path dyn ChildIdentity {
    fn from(path: &'path HardwareIndicatorPath) -> Self {
        match path {
            HardwareIndicatorPath::Power(child) => child,
            HardwareIndicatorPath::Compute(child) => child,
            HardwareIndicatorPath::MemoryBoard(child) => child,
            HardwareIndicatorPath::Gpu(_, child) => child,
        }
    }
}

impl From<PlacedChild<HardwareGroupKey, PowerIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<HardwareGroupKey, PowerIndicatorKey>) -> Self {
        IndicatorPath::Hardware(HardwareIndicatorPath::Power(placed.child))
    }
}

impl From<PlacedChild<HardwareGroupKey, ComputeIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<HardwareGroupKey, ComputeIndicatorKey>) -> Self {
        IndicatorPath::Hardware(HardwareIndicatorPath::Compute(placed.child))
    }
}

impl From<PlacedChild<HardwareGroupKey, MemoryIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<HardwareGroupKey, MemoryIndicatorKey>) -> Self {
        IndicatorPath::Hardware(HardwareIndicatorPath::MemoryBoard(placed.child))
    }
}

impl From<PlacedChild<HardwareGroupKey, GpuIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<HardwareGroupKey, GpuIndicatorKey>) -> Self {
        let HardwareGroupKey::Gpu(bus) = placed.group else {
            unreachable!("these indicators belong to another group")
        };
        IndicatorPath::Hardware(HardwareIndicatorPath::Gpu(bus, placed.child))
    }
}
