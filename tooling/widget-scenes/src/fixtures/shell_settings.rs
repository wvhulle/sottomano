use sottomano_panel_nodes::group_menus::group_menu_state::GroupMenuTopic;
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_toml_config::{Config, screen_edges::Position};

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

pub fn surface_settings(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(
        MenuSeed {
            topic: GroupMenuTopic::Settings,
            position: Position::Bottom,
            families: vec![
                IndicatorGroupFamily::PanelSettings,
                IndicatorGroupFamily::WindowListSettings,
                IndicatorGroupFamily::SidebarSettings,
                IndicatorGroupFamily::NotificationSettings,
                IndicatorGroupFamily::CompositorStyling,
                IndicatorGroupFamily::GroupMenuSettings,
                IndicatorGroupFamily::GroupMenuBehaviour,
            ],
            messages: Vec::new(),
        },
        config,
        clock,
    )
}
