use sottomano_menus::{
    group_indicators::toggle_control::ToggleMessage,
    group_menus::group_menu_state::GroupMenuTopic,
    panel_menus::menu_routing::PanelMenusMessage,
    top_end_zone::{
        TopEndMessage,
        display_menu::{
            dark_mode_group::{DarkModeMessage, color_mode_switch::ColorModeSwitchMessage},
            menu_routing::DisplayMenuMessage,
        },
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    delivery_cadence_drivers::DeliveryCadence,
    screen_brightness_color::{solar_switch_schedule::ColorMode, umbra_dark_mode::DarkMode},
};
use sottomano_toml_config::{Config, screen_edges::Position};

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

#[must_use]
pub fn seed(_clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: GroupMenuTopic::Display,
        position: Position::Top,
        families: vec![IndicatorGroupFamily::DarkMode],
        messages: vec![PanelMenusMessage::TopEnd(TopEndMessage::Display(
            DisplayMenuMessage::DarkMode(DarkModeMessage::ColorMode(
                ColorModeSwitchMessage::Toggle(ToggleMessage::Sample(
                    SnapshotDelivery::fixture_delivered(
                        Ok(DarkMode {
                            color_mode: ColorMode::Dark,
                        }),
                        DeliveryCadence::LivePush,
                    ),
                )),
            )),
        ))],
    }
}

pub fn group(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}
