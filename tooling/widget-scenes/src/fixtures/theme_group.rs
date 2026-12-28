use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::{menu_paths::MenuPath, zone_menu_keys::BottomStartMenuKey},
};
use sottomano_toml_config::{Config, screen_edges::Position};

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

pub fn group(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(
        MenuSeed {
            topic: MenuPath::from(BottomStartMenuKey::Settings),
            position: Position::Bottom,
            families: vec![IndicatorGroupFamily::Theme],
            messages: Vec::new(),
        },
        config,
        clock,
    )
}
