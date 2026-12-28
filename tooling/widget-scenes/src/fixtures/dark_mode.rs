use sottomano_panel_menus::{
    panel_bars::top_bar::TopBarMessage, panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_panel_nodes::group_indicators::toggle_control::ToggleMessage;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::{menu_paths::MenuPath, zone_menu_keys::TopEndMenuKey},
};
use sottomano_system_readings::screen_brightness_color::{
    solar_switch_schedule::ColorMode, umbra_dark_mode::DarkMode,
};
use sottomano_toml_config::screen_edges::Position;
use sottomano_top_end_zone::{
    TopEndMessage,
    display_menu::{dark_mode_group::DarkModeMessage, menu_routing::DisplayMenuMessage},
};

use crate::showcased_group::MenuSeed;

#[must_use]
pub fn seed(_clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: MenuPath::from(TopEndMenuKey::Display),
        position: Position::Top,
        families: vec![IndicatorGroupFamily::DarkMode],
        messages: Vec::new(),
    }
}

#[must_use]
pub fn color_mode_sample(color_mode: ColorMode) -> PanelMenusMessage {
    PanelMenusMessage::Top(TopBarMessage::End(TopEndMessage::Display(
        DisplayMenuMessage::DarkMode(DarkModeMessage::ColorMode(ToggleMessage::Sample(Ok(
            DarkMode { color_mode },
        )))),
    )))
}
