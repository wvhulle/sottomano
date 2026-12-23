use sottomano_panel_nodes::group_indicators::node_tree::CardedNode;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::cpu_memory_compute::pci_gpu_samples::GpuDiscoverySource;
use sottomano_toml_config::Config;

use super::{gpu_card::GpuCard, gpu_load::GpuLoadFromParent};

impl GpuCard {
    pub fn card(
        &self,
        discovery: &LatestSourceValue<GpuDiscoverySource>,
        row: &NodeName,
        config: &Config,
        clock: Clock,
    ) -> Option<HoverCard> {
        let headline_name = self.gpu_load.name();
        let row = self.state.headline_row(row, &headline_name);
        match row {
            name if *name == self.gpu_load.name() => Some(self.gpu_load.hover_card(
                config,
                clock,
                GpuLoadFromParent {
                    device: &self.device,
                    discovery,
                },
                &self.state,
            )),
            name if *name == self.gpu_core_clock.name() => {
                Some(
                    self.gpu_core_clock
                        .hover_card(config, clock, &self.device, &self.state),
                )
            }
            name if *name == self.gpu_memory_use.name() => {
                Some(
                    self.gpu_memory_use
                        .hover_card(config, clock, &self.device, &self.state),
                )
            }
            name if *name == self.gpu_temperature.name() => {
                Some(
                    self.gpu_temperature
                        .hover_card(config, clock, &self.device, &self.state),
                )
            }
            name if *name == self.gpu_power.name() => {
                Some(
                    self.gpu_power
                        .hover_card(config, clock, &self.device, &self.state),
                )
            }
            _ => None,
        }
    }
}
