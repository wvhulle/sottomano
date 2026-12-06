pub mod compute_group;
pub mod gpu_group;
pub mod memory_board_group;
pub mod menu_routing;
pub mod power_group;

use self::{
    compute_group::ComputeGroup, gpu_group::GpuGroup, memory_board_group::MemoryBoardGroup,
    power_group::PowerGroup,
};
use crate::group_indicators::panel_node::{ErasedGroup, ErasedNode};

#[derive(Default)]
pub struct HardwareMenu {
    pub power_group: PowerGroup,
    pub compute_group: ComputeGroup,
    pub memory_board_group: MemoryBoardGroup,
    pub gpu_group: GpuGroup,
}

impl HardwareMenu {
    #[must_use]
    pub fn group_nodes(&self) -> Vec<ErasedNode<'_>> {
        [
            ErasedGroup(&self.power_group).into(),
            ErasedGroup(&self.compute_group).into(),
            ErasedGroup(&self.memory_board_group).into(),
        ]
        .into_iter()
        .chain(self.gpu_group.group_nodes())
        .collect()
    }
}
