use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::{menu_paths::MenuPath, zone_menu_keys::BottomStartMenuKey},
};
use sottomano_toml_config::{Config, screen_edges::Position};

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

pub fn surface_settings(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(
        MenuSeed {
            topic: MenuPath::from(BottomStartMenuKey::Settings),
            position: Position::Bottom,
            families: vec![
                IndicatorGroupFamily::Panels,
                IndicatorGroupFamily::WindowListSettings,
                IndicatorGroupFamily::SidebarSettings,
                IndicatorGroupFamily::NotificationPopups,
                IndicatorGroupFamily::Windows,
                IndicatorGroupFamily::Menus,
                IndicatorGroupFamily::GroupMenuBehaviour,
            ],
            messages: Vec::new(),
        },
        config,
        clock,
    )
}
