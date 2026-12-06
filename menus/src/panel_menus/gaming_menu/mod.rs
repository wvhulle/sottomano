use crate::{
    group_indicators::panel_node::BoxedNode, group_menus::group_menu_state::GroupMenuState,
};
pub mod gamepad_group;
pub mod menu_routing;
pub mod steam_downloads_group;
pub mod steam_games_group;

use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    icon_catalog::drawable_icon_catalog::IconCatalog,
};
use sottomano_toml_config::Config;

use self::{
    gamepad_group::GamepadGroup,
    steam_downloads_group::{SteamDownloadActivity, SteamDownloadsGroup},
    steam_games_group::SteamGamesGroup,
};
use crate::group_menus::group_menu_view::MenuHandleBadge;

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
            return icon_catalog
                .drawable_icon(&running_game_icon)
                .map_or(MenuHandleBadge::Unbadged, |drawable_icon| {
                    MenuHandleBadge::ImageBadged(drawable_icon.handle.clone())
                });
        }
        match self.steam_downloads_group.download_activity() {
            SteamDownloadActivity::Downloading => {
                MenuHandleBadge::Badged(Phosphor::ArrowDown(Weight::Bold))
            }
            SteamDownloadActivity::Quiet => MenuHandleBadge::Unbadged,
        }
    }
}

impl GamingMenu {
    pub fn group_nodes<'model>(
        &'model self,
        config: &'model Config,
        node_states: &'model GroupMenuState,
        icon_catalog: &'model IconCatalog,
    ) -> Vec<BoxedNode<'model>> {
        self.gamepad_group
            .group_nodes(config, node_states, &config.panel_menus.gaming.gamepad)
            .into_iter()
            .chain(self.steam_downloads_group.group_nodes(config, node_states))
            .chain(
                self.steam_games_group
                    .group_nodes(config, node_states, icon_catalog),
            )
            .collect()
    }
}
