pub mod gamepad_group;
pub mod menu_routing;
pub mod steam_downloads_group;
pub mod steam_games_group;

use sottomano_panel_nodes::group_menus::group_menu_view::MenuHandleBadge;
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
    pub fn handle_badge(&self, icon_catalog: &IconCatalog) -> MenuHandleBadge {
        if let Some(running_game_icon) = self.steam_games_group.running_game_icon_request() {
            return match icon_catalog.drawable_icon(&running_game_icon) {
                IconLookup::Drawable(drawable_icon) => {
                    MenuHandleBadge::ImageBadged(drawable_icon.handle.clone())
                }
                IconLookup::Pending | IconLookup::Missing => MenuHandleBadge::Unbadged,
            };
        }
        match self.steam_downloads_group.download_activity() {
            SteamDownloadActivity::Downloading => {
                MenuHandleBadge::Badged(Phosphor::ArrowDown(Weight::Bold))
            }
            SteamDownloadActivity::Quiet => MenuHandleBadge::Unbadged,
        }
    }
}
