#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HardwareGroupKey {
    Power,
    Compute,
    MemoryBoard,
    Gpu,
}
