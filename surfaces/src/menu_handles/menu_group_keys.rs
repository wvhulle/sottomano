use sottomano_system_readings::cpu_memory_compute::pci_gpu_samples::PciBusId;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HardwareGroupKey {
    Power,
    Compute,
    MemoryBoard,
    Gpu(PciBusId),
}
