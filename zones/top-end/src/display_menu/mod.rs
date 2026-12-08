pub mod color_temperature_group;
pub mod dark_mode_group;
pub mod menu_routing;
pub mod monitor_group;
pub mod wallpaper_group;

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
            color_temperature_group: ColorTemperatureGroup::new(config),
            wallpaper_group: WallpaperGroup::new(secrets),
        }
    }
}
