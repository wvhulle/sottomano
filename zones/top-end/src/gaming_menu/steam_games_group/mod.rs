use sottomano_panel_nodes::group_indicators::node_tree::settle_discovered_groups;
use sottomano_surfaces::{
    indicator_group_key::NodeName, menu_handles::menu_group_keys::GamingGroupKey,
};

use super::{GamingMenu, GamingReadings};
mod game_processes;
mod install_size;
pub mod library_groups;
pub mod protondb_rating;
mod running_game;
mod steam_pages;
mod steam_tool;
mod steam_tools;

use sottomano_surfaces::hover_cards::latest_source_value::LatestSourceValue;
use sottomano_system_readings::steam_client_files::{
    running_steam_games::{RunningSteamGame, RunningSteamGamesSource},
    steam_app_kinds::SteamLibraryRole,
    steam_app_manifests::InstalledSteamApp,
    steam_library_usage::{SteamLibraryFolderUsage, SteamLibraryUsageSource},
    steam_log_lines::SteamAppId,
};
use uom::si::f64::Ratio;

pub use self::{
    library_groups::{SteamGame, SteamGameIndicatorMessage, SteamGameMessage},
    steam_tools::{SteamTools, SteamToolsMessage},
};
use super::steam_library_entries::{entries_in_role, library_share};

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

fn game_activities(readings: &GamingReadings) -> Vec<RunningGameActivity<'_>> {
    let Some(library_usage) = readings.library_usage.get() else {
        return Vec::new();
    };
    readings
        .running_games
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
                    library: &readings.library_usage,
                },
                running_game,
                running_games: &readings.running_games,
            })
        })
        .collect()
}

fn running_activity(readings: &GamingReadings, app_id: SteamAppId) -> RunningGameActivity<'_> {
    game_activities(readings)
        .into_iter()
        .find(|activity| activity.installed_game.installed_app.app_id == app_id)
        .expect("a game group is removed when its game stops")
}

impl GamingMenu {
    pub(super) fn settle_running_games(
        &mut self,
        readings: &GamingReadings,
    ) -> Vec<GamingGroupKey> {
        settle_discovered_groups(
            &mut self.groups,
            |key| matches!(key, GamingGroupKey::SteamGame(_)),
            game_activities(readings).into_iter().map(|activity| {
                let game = activity.installed_game.installed_app;
                (GamingGroupKey::SteamGame(game.app_id), move || {
                    let name = NodeName::Named(game.name.clone().into());
                    Box::new(SteamGame::new(game.app_id, name)) as Box<_>
                })
            }),
        )
    }
}
