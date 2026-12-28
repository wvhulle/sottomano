use std::{
    collections::{BTreeMap, HashMap},
    fmt::{self, Display, Formatter},
    ops::Index,
};

use sottomano_compositor_model::compositor_output_facts::OutputInfo;
use sottomano_panel_nodes::group_indicators::node_tree::{MenuGroup, panel_node::PanelNode};
use sottomano_surfaces::menu_handles::{
    menu_group_keys::DisplayGroupKey, menu_labels::MenuLabel, zone_menu_keys::TopEndMenuKey,
};
use sottomano_toml_config::{Config, SecretPaths};

use self::{
    color_temperature_group::ColorTemperatureGroup,
    dark_mode_group::{DarkModeGroup, DarkModeReadings},
    menu_routing::DisplayMenuMessage,
    monitor_group::MonitorGroup,
    unsplash_wallpaper_group::UnsplashWallpaperGroup,
};

pub mod color_temperature_group;
pub mod dark_mode_group;
pub mod menu_routing;
pub mod monitor_group;
pub mod unsplash_wallpaper_group;

pub struct DisplayMenu {
    pub groups: BTreeMap<DisplayGroupKey, Box<dyn MenuGroup<DisplayMenu>>>,
}

#[derive(Clone, Copy)]
pub struct DisplayInput<'menu> {
    pub dark_mode: &'menu DarkModeReadings,
    pub outputs: &'menu HashMap<String, OutputInfo>,
}

impl DisplayMenu {
    #[must_use]
    pub fn new(config: &Config, secrets: &SecretPaths) -> Self {
        let groups: [(DisplayGroupKey, Box<dyn MenuGroup<DisplayMenu>>); 4] = [
            (DisplayGroupKey::Monitor, Box::<MonitorGroup>::default()),
            (DisplayGroupKey::DarkMode, Box::<DarkModeGroup>::default()),
            (
                DisplayGroupKey::ColorTemperature,
                Box::new(ColorTemperatureGroup::new(config)),
            ),
            (
                DisplayGroupKey::Wallpaper,
                Box::new(UnsplashWallpaperGroup::from(secrets)),
            ),
        ];
        Self {
            groups: BTreeMap::from(groups),
        }
    }
}

impl Index<DisplayGroupKey> for DisplayMenu {
    type Output = dyn MenuGroup<DisplayMenu>;

    fn index(&self, key: DisplayGroupKey) -> &Self::Output {
        self.groups[&key].as_ref()
    }
}

impl Display for DisplayMenu {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(MenuLabel::from(TopEndMenuKey::Display).title)
    }
}

impl PanelNode for DisplayMenu {
    type ChildKey = DisplayGroupKey;
    type Child = dyn MenuGroup<DisplayMenu>;
    type ChildMessage = DisplayMenuMessage;
    type ChildInput<'parent> = DisplayInput<'parent>;
    type Message = DisplayMenuMessage;

    fn child_keys(&self) -> impl Iterator<Item = DisplayGroupKey> {
        self.groups.keys().copied()
    }
}
