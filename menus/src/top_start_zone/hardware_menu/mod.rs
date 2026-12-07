use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::IndicatorKey,
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
};
use sottomano_toml_config::Config;

use self::{
    compute_group::ComputeGroup, gpu_group::GpuGroup, memory_board_group::MemoryBoardGroup,
    power_group::PowerGroup,
};
use crate::group_indicators::node_tree::{HoverCarded, NodeCard};

pub mod compute_group;
pub mod gpu_group;
pub mod memory_board_group;
pub mod menu_routing;
pub mod power_group;

pub struct HardwareMenu {
    pub power_group: PowerGroup,
    pub compute_group: ComputeGroup,
    pub memory_board_group: MemoryBoardGroup,
    pub gpu_group: GpuGroup,
}

impl HardwareMenu {
    #[must_use]
    pub fn new() -> Self {
        Self {
            power_group: PowerGroup::new(),
            compute_group: ComputeGroup::new(),
            memory_board_group: MemoryBoardGroup::new(),
            gpu_group: GpuGroup::new(),
        }
    }

    #[must_use]
    pub fn card(&self, key: &IndicatorKey, config: &Config, clock: Clock) -> NodeCard {
        let identity = &key.group;
        let row = &NodeName::Named(key.name.clone());
        match identity.family {
            IndicatorGroupFamily::Power => self.power_group.card(config, clock, row),
            IndicatorGroupFamily::Compute => self.compute_group.card(config, clock, row),
            IndicatorGroupFamily::MemoryBoard => self.memory_board_group.card(config, clock, row),
            IndicatorGroupFamily::Gpu => self.gpu_group.card(identity, row, config, clock),
            _ => NodeCard::default(),
        }
    }
}
