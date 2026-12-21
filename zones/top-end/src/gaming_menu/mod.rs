pub mod gamepad_group;
pub mod menu_routing;
pub mod steam_downloads_group;
pub mod steam_games_group;

use sottomano_panel_nodes::group_menus::group_menu_view::{
    MenuHandleBadge, MenuHandleIcon, MenuHandleLook,
};
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    icon_catalog::drawable_icon_catalog::{IconCatalog, IconLookup},
};

use self::{
    gamepad_group::GamepadGroup,
    steam_downloads_group::{SteamDownloadActivity, SteamDownloadsGroup},
    steam_games_group::SteamGamesGroup,
};

#[derive(Default)]
pub struct GamingMenu {
    pub gamepad_group: GamepadGroup,
    pub steam_downloads_group: SteamDownloadsGroup,
    pub steam_games_group: SteamGamesGroup,
}

impl GamingMenu {
    #[must_use]
    pub fn handle_look(&self, icon_catalog: &IconCatalog) -> MenuHandleLook {
        let icon = match self.steam_games_group.running_game_icon_request() {
            Some(running_game_icon) => match icon_catalog.drawable_icon(&running_game_icon) {
                IconLookup::Drawable(drawable_icon) => {
                    MenuHandleIcon::Image(drawable_icon.handle.clone())
                }
                IconLookup::Pending | IconLookup::Missing => MenuHandleIcon::TopicGlyph,
            },
            None => MenuHandleIcon::TopicGlyph,
        };
        let badge = match self.steam_downloads_group.download_activity() {
            SteamDownloadActivity::Downloading => {
                MenuHandleBadge::Badged(Phosphor::ArrowDown(Weight::Bold))
            }
            SteamDownloadActivity::Quiet => MenuHandleBadge::Unbadged,
        };
        MenuHandleLook { icon, badge }
    }
}
