pub mod compute_group;
pub mod gpu_group;
pub mod memory_board_group;
pub mod menu_routing;
pub mod power_group;

use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_toml_config::Config;

use self::{
    compute_group::ComputeGroup, gpu_group::GpuGroup, memory_board_group::MemoryBoardGroup,
    power_group::PowerGroup,
};
use crate::group_indicators::{
    indicator_group_content::IndicatorGroupContent, panel_node::NodeAlerts,
};

#[derive(Default)]
pub struct HardwareMenu {
    pub power_group: PowerGroup,
    pub compute_group: ComputeGroup,
    pub memory_board_group: MemoryBoardGroup,
    pub gpu_group: GpuGroup,
}

impl HardwareMenu {
    pub fn collapse(&mut self) {
        self.power_group.collapse();
        self.compute_group.collapse();
        self.memory_board_group.collapse();
        self.gpu_group.collapse();
    }

    #[must_use]
    pub fn group_contents<'view>(
        &'view self,
        config: &'view Config,
        clock: Clock,
    ) -> Vec<IndicatorGroupContent<'view>> {
        let locale = config.calendar.locale;
        [
            self.power_group.group_content(config),
            self.compute_group.group_content(clock, locale),
            self.memory_board_group.group_content(locale),
        ]
        .into_iter()
        .chain(self.gpu_group.group_contents())
        .collect()
    }

    #[must_use]
    pub fn handle_alerts(&self, config: &Config, clock: Clock) -> NodeAlerts {
        let locale = config.calendar.locale;
        [
            self.compute_group.handle_alerts(locale, clock),
            self.gpu_group.handle_alerts(locale, clock),
            self.memory_board_group.handle_alerts(locale, clock),
            self.power_group.handle_alerts(
                locale,
                &config.panel_menus.hardware.power.sounds,
                clock,
            ),
        ]
        .into_iter()
        .collect()
    }
}
