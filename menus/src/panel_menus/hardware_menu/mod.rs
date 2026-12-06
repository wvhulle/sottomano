pub mod compute_group;
pub mod gpu_group;
pub mod memory_board_group;
pub mod menu_routing;
pub mod power_group;

use sottomano_toml_config::Config;

use self::{
    compute_group::{ComputeGroup, ComputeGroupNode},
    gpu_group::GpuGroup,
    memory_board_group::{MemoryBoardGroup, MemoryBoardGroupNode},
    power_group::{PowerGroup, PowerGroupNode},
};
use crate::{
    group_indicators::panel_node::BoxedNode, group_menus::group_menu_state::GroupMenuState,
};

#[derive(Default)]
pub struct HardwareMenu {
    pub power_group: PowerGroup,
    pub compute_group: ComputeGroup,
    pub memory_board_group: MemoryBoardGroup,
    pub gpu_group: GpuGroup,
}

impl HardwareMenu {
    #[must_use]
    pub fn group_nodes<'model>(
        &'model self,
        config: &'model Config,
        node_states: &'model GroupMenuState,
    ) -> Vec<BoxedNode<'model>> {
        let fixed_groups: [BoxedNode<'model>; 3] = [
            Box::new(PowerGroupNode {
                power: &self.power_group,
                config,
                node_states,
            }),
            Box::new(ComputeGroupNode {
                compute: &self.compute_group,
                config,
                node_states,
            }),
            Box::new(MemoryBoardGroupNode {
                memory_board: &self.memory_board_group,
                config,
                node_states,
            }),
        ];
        fixed_groups
            .into_iter()
            .chain(self.gpu_group.group_nodes(config, node_states))
            .collect()
    }
}
