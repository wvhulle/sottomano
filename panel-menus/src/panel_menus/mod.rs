use std::{collections::BTreeMap, ops::Index};

use sottomano_surfaces::{
    menu_handles::menu_paths::BarKey, notification_toasts::toast_preferences::ToastArrangement,
    window_list::workspace_window_rows::WindowList,
    workspace_switcher::switcher_state::WorkspaceSwitcher,
};
use sottomano_system_readings::desktop_windows_apps::window_edge_placement::Placement;
use sottomano_top_center_zone::agenda_menu::notification_group::pending_notifications::NotificationStatus;

use crate::panel_bars::{RootBar, bottom_bar::BottomBar, top_bar::TopBar};
mod menu_lookup;
pub mod menu_routing;
pub mod panel_alerts;
pub mod shared_menu_state;
pub mod theme_adoption;
pub mod window_menu_bar;

use std::collections::HashMap;

use sottomano_compositor_model::compositor_output_facts::OutputInfo;
use sottomano_panel_nodes::group_menus::group_menu_presentation::MenuBehaviour;
use sottomano_surfaces::{
    background_runtime::clock::Clock, icon_catalog::drawable_icon_catalog::IconCatalog,
};
use sottomano_system_commands::compositor_rule_files::CompositorRulesFile;
use sottomano_system_readings::desktop_windows_apps::desktop_entries::DesktopEntries;
use sottomano_toml_config::{Config, SecretPaths};

use self::shared_menu_state::SharedMenuState;

#[derive(Clone, Copy)]
pub struct ShellReadings<'shell> {
    pub desktop_entries: &'shell DesktopEntries,
    pub icon_catalog: &'shell IconCatalog,
    pub outputs: &'shell HashMap<String, OutputInfo>,
    pub window_placement: &'shell Placement,
    pub notification_status: NotificationStatus,
    pub workspace_switcher: &'shell WorkspaceSwitcher,
    pub window_list: &'shell WindowList,
    pub toast_arrangement: ToastArrangement,
    pub menu_behaviour: MenuBehaviour,
    pub menu_output: &'shell str,
}

pub struct PanelMenus {
    pub shared_state: SharedMenuState,
    pub bars: BTreeMap<BarKey, Box<dyn RootBar>>,
}

impl PanelMenus {
    #[must_use]
    pub fn new(
        config: &Config,
        secrets: &SecretPaths,
        compositor_rules: CompositorRulesFile,
        clock: Clock,
    ) -> Self {
        let bars: [(BarKey, Box<dyn RootBar>); 2] = [
            (BarKey::Top, Box::new(TopBar::new(config, secrets))),
            (BarKey::Bottom, Box::new(BottomBar::new(secrets))),
        ];
        Self {
            shared_state: SharedMenuState::new(config, compositor_rules, clock),
            bars: BTreeMap::from(bars),
        }
    }
}

impl Index<BarKey> for PanelMenus {
    type Output = dyn RootBar;

    fn index(&self, key: BarKey) -> &Self::Output {
        self.bars[&key].as_ref()
    }
}
