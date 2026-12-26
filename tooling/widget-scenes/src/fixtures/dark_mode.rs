use sottomano_panel_menus::panel_menus::menu_routing::PanelMenusMessage;
use sottomano_panel_nodes::{
    group_indicators::toggle_control::ToggleMessage, group_menus::group_menu_state::GroupMenuTopic,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_key::IndicatorGroupFamily,
};
use sottomano_system_readings::screen_brightness_color::{
    solar_switch_schedule::ColorMode, umbra_dark_mode::DarkMode,
};
use sottomano_toml_config::screen_edges::Position;
use sottomano_top_end_zone::{
    TopEndMessage,
    display_menu::{
        dark_mode_group::{DarkModeMessage, color_mode_switch::ColorModeSwitchMessage},
        menu_routing::DisplayMenuMessage,
    },
};

use crate::showcased_group::MenuSeed;

#[must_use]
pub fn seed(_clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: GroupMenuTopic::Display,
        position: Position::Top,
        families: vec![IndicatorGroupFamily::DarkMode],
        messages: Vec::new(),
    }
}

#[must_use]
pub fn color_mode_sample(color_mode: ColorMode) -> PanelMenusMessage {
    PanelMenusMessage::TopEnd(TopEndMessage::Display(DisplayMenuMessage::DarkMode(
        DarkModeMessage::ColorMode(ColorModeSwitchMessage::Toggle(ToggleMessage::Sample(Ok(
            DarkMode { color_mode },
        )))),
    )))
}
