use self::{
    color_temperature_group::ColorTemperatureGroupNode, dark_mode_group::DarkModeGroupNode,
    monitor_group::MonitorGroupNode, wallpaper_group::WallpaperGroupNode,
};
use crate::{
    group_indicators::panel_node::BoxedNode, group_menus::group_menu_state::GroupMenuState,
};
pub mod color_temperature_group;
pub mod dark_mode_group;
pub mod menu_routing;
pub mod monitor_group;
pub mod wallpaper_group;

use std::collections::HashMap;

use sottomano_compositor_model::compositor_output_facts::OutputInfo;
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_toml_config::{Config, SecretPaths};

use self::{
    color_temperature_group::ColorTemperatureGroup, dark_mode_group::DarkModeGroup,
    monitor_group::MonitorGroup, wallpaper_group::WallpaperGroup,
};

pub struct DisplayMenu {
    pub monitor_group: MonitorGroup,
    pub dark_mode_group: DarkModeGroup,
    pub color_temperature_group: ColorTemperatureGroup,
    pub wallpaper_group: WallpaperGroup,
}

impl DisplayMenu {
    #[must_use]
    pub fn new(config: &Config, secrets: &SecretPaths, clock: Clock) -> Self {
        Self {
            monitor_group: MonitorGroup::default(),
            dark_mode_group: DarkModeGroup::new(clock),
            color_temperature_group: ColorTemperatureGroup::new(
                config.launched_programs.color_temperature_service.clone(),
            ),
            wallpaper_group: WallpaperGroup::new(secrets),
        }
    }
}

impl DisplayMenu {
    pub fn group_nodes<'model>(
        &'model self,
        config: &'model Config,
        node_states: &'model GroupMenuState,
        outputs: &'model HashMap<String, OutputInfo>,
    ) -> Vec<BoxedNode<'model>> {
        vec![
            Box::new(MonitorGroupNode {
                monitor: &self.monitor_group,
                outputs,
                config,
                node_states,
            }),
            Box::new(DarkModeGroupNode {
                dark_mode: &self.dark_mode_group,
                config,
                node_states,
            }),
            Box::new(ColorTemperatureGroupNode {
                color_temperature: &self.color_temperature_group,
                config,
                node_states,
            }),
            Box::new(WallpaperGroupNode {
                wallpaper: &self.wallpaper_group,
                config,
                node_states,
            }),
        ]
    }
}
