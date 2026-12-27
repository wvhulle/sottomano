mod game_processes;
mod install_size;
pub mod library_groups;
pub mod protondb_rating;
mod running_game;
mod steam_game_card;
mod steam_games_collection;
mod steam_pages;
mod steam_tool_row;
mod steam_tools;

use std::collections::BTreeMap;

use sottomano_panel_nodes::group_indicators::node_tree::{NodeStateMessage, RestoredStates};
use sottomano_surfaces::hover_cards::latest_source_value::LatestSourceValue;
use sottomano_system_readings::{
    Source,
    steam_client_files::{
        running_steam_games::{RunningSteamGame, RunningSteamGames, RunningSteamGamesSource},
        steam_app_kinds::SteamLibraryRole,
        steam_app_manifests::InstalledSteamApp,
        steam_library_usage::{
            SteamLibraryFolderUsage, SteamLibraryUsage, SteamLibraryUsageSource,
        },
        steam_log_lines::SteamAppId,
    },
    theme_icons::icon_requests::IconRequest,
};
use uom::si::f64::Ratio;

pub use self::{
    library_groups::{SteamGame, SteamGameFromParent, SteamGameMessage},
    steam_tools::{SteamTools, SteamToolsMessage},
};
use super::steam_library_entries::{entries_in_role, library_share, steam_game_icon_request};

#[derive(Debug, Clone)]
pub enum SteamGamesMessage {
    RunningGames(Result<RunningSteamGames, <RunningSteamGamesSource as Source>::SourceError>),
    Game(SteamAppId, SteamGameMessage),
    Tools(SteamToolsMessage),
    Shared(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct GameRowFromParent<'parent> {
    pub activity: RunningGameActivity<'parent>,
}

#[derive(Clone, Copy)]
pub struct InstalledGame<'library> {
    pub installed_app: &'library InstalledSteamApp,
    pub folder_usage: &'library SteamLibraryFolderUsage,
    pub library_share: Ratio,
    pub library: &'library LatestSourceValue<SteamLibraryUsageSource>,
}

#[derive(Clone, Copy)]
pub struct RunningGameActivity<'library> {
    pub installed_game: InstalledGame<'library>,
    pub running_game: &'library RunningSteamGame,
    pub running_games: &'library LatestSourceValue<RunningSteamGamesSource>,
}

pub struct SteamGamesGroup {
    pub running_games: LatestSourceValue<RunningSteamGamesSource>,
    pub games: BTreeMap<SteamAppId, SteamGame>,
    pub tools: SteamTools,
    pub stored: RestoredStates,
}

impl Default for SteamGamesGroup {
    fn default() -> Self {
        Self {
            running_games: LatestSourceValue::default(),
            games: BTreeMap::new(),
            tools: SteamTools::default(),
            stored: RestoredStates::Unrestored,
        }
    }
}

impl SteamGamesGroup {
    #[must_use]
    pub fn icon_requests(&self) -> Vec<IconRequest> {
        self.running_games
            .get()
            .into_iter()
            .flat_map(|running| running.games.iter())
            .map(|running_game| steam_game_icon_request(running_game.app_id))
            .collect()
    }

    #[must_use]
    pub fn running_game_icon_request(&self) -> Option<IconRequest> {
        let running_game = self.running_games.get()?.games.first()?;
        Some(steam_game_icon_request(running_game.app_id))
    }
}

fn game_activities<'library>(
    running_games_source: &'library LatestSourceValue<RunningSteamGamesSource>,
    library: &'library LatestSourceValue<SteamLibraryUsageSource>,
    library_usage: &'library SteamLibraryUsage,
) -> Vec<RunningGameActivity<'library>> {
    running_games_source
        .get()
        .into_iter()
        .flat_map(|running| running.games.iter())
        .filter_map(|running_game| {
            let entry = entries_in_role(library_usage, SteamLibraryRole::Playable)
                .find(|entry| entry.installed_app.app_id == running_game.app_id)?;
            Some(RunningGameActivity {
                installed_game: InstalledGame {
                    installed_app: entry.installed_app,
                    folder_usage: entry.folder_usage,
                    library_share: library_share(entry.installed_app, library_usage),
                    library,
                },
                running_game,
                running_games: running_games_source,
            })
        })
        .collect()
}
