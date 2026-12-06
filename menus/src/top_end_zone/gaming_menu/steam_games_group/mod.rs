mod game_processes;
mod install_size;
pub mod library_groups;
pub mod protondb_rating;
mod running_game;
mod steam_game_card;
mod steam_games_collection;
mod steam_pages;
mod steam_tools;

use std::{cmp::Reverse, collections::BTreeMap};

use sottomano_system_readings::{
    SnapshotDelivery,
    steam_client_files::{
        running_steam_games::{RunningSteamGame, RunningSteamGames},
        steam_app_kinds::SteamLibraryRole,
        steam_app_manifests::InstalledSteamApp,
        steam_library_usage::{SteamLibraryFolderUsage, SteamLibraryUsage},
        steam_log_lines::SteamAppId,
    },
    theme_icons::icon_requests::{IconRequest, window_theme_icon_request},
};
use uom::si::{f64::Ratio, ratio::ratio};

pub use self::{
    library_groups::{SteamGame, SteamGameInput, SteamGameMessage},
    steam_games_collection::SteamGamesInput,
    steam_tools::{SteamTools, SteamToolsMessage, ToolsInput},
};
use crate::group_indicators::{
    node_tree::{NodePlace, NodeStateMessage, RestoredStates},
    subscribed_snapshot::SubscribedSnapshot,
};

pub(super) fn steam_game_icon_request(app_id: SteamAppId) -> IconRequest {
    window_theme_icon_request(&format!("steam_icon_{}", app_id.number))
}

#[derive(Debug, Clone)]
pub enum SteamGamesMessage {
    RunningGames(SnapshotDelivery<RunningSteamGames>),
    LibraryUsage(SnapshotDelivery<SteamLibraryUsage>),
    Game(SteamAppId, SteamGameMessage),
    Tools(SteamToolsMessage),
    Shared(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct GameRowInput<'input> {
    pub activity: GameActivity<'input>,
    pub place: NodePlace,
}

struct LibraryEntry<'library> {
    installed_app: &'library InstalledSteamApp,
    folder_usage: &'library SteamLibraryFolderUsage,
}

#[derive(Clone, Copy)]
pub struct InstalledGame<'library> {
    installed_app: &'library InstalledSteamApp,
    folder_usage: &'library SteamLibraryFolderUsage,
    library_share: Ratio,
}

#[derive(Clone, Copy)]
pub enum GameActivity<'library> {
    Installed(InstalledGame<'library>),
    Running {
        installed_game: InstalledGame<'library>,
        running_game: &'library RunningSteamGame,
    },
}

impl GameActivity<'_> {
    pub(super) const fn installed_game(&self) -> &InstalledGame<'_> {
        match self {
            GameActivity::Installed(installed_game)
            | GameActivity::Running { installed_game, .. } => installed_game,
        }
    }
}

fn library_entries(library_usage: &SteamLibraryUsage) -> impl Iterator<Item = LibraryEntry<'_>> {
    library_usage
        .folders
        .iter()
        .flat_map(|folder_usage| {
            folder_usage
                .library_folder
                .installed_apps
                .iter()
                .map(move |installed_app| LibraryEntry {
                    installed_app,
                    folder_usage,
                })
        })
        .filter(|entry| entry.installed_app.size_on_disk_bytes > 0)
}

fn entries_in_role(
    library_usage: &SteamLibraryUsage,
    role: SteamLibraryRole,
) -> impl Iterator<Item = LibraryEntry<'_>> {
    library_entries(library_usage).filter(move |entry| {
        library_usage
            .app_kinds
            .installed_app_kind(entry.installed_app.app_id)
            .library_role()
            == role
    })
}

fn library_share(installed_app: &InstalledSteamApp, library_bytes: u64) -> Ratio {
    let game_bytes = installed_app.size_on_disk_bytes as f64;
    let total_bytes = library_bytes.max(1) as f64;
    Ratio::new::<ratio>((game_bytes / total_bytes).clamp(0.0, 1.0))
}

pub struct SteamGamesGroup {
    pub running_games: SubscribedSnapshot<RunningSteamGames>,
    pub library_usage: SubscribedSnapshot<SteamLibraryUsage>,
    pub games: BTreeMap<SteamAppId, SteamGame>,
    pub tools: SteamTools,
    pub stored: RestoredStates,
}

impl Default for SteamGamesGroup {
    fn default() -> Self {
        Self {
            running_games: SubscribedSnapshot::default(),
            library_usage: SubscribedSnapshot::default(),
            games: BTreeMap::new(),
            tools: SteamTools::default(),
            stored: RestoredStates::Unrestored,
        }
    }
}

impl SteamGamesGroup {
    #[must_use]
    pub fn icon_requests(&self) -> Vec<IconRequest> {
        self.library_usage
            .get()
            .into_iter()
            .flat_map(|library_usage| entries_in_role(library_usage, SteamLibraryRole::Playable))
            .map(|entry| steam_game_icon_request(entry.installed_app.app_id))
            .collect()
    }

    #[must_use]
    pub fn running_game_icon_request(&self) -> Option<IconRequest> {
        let running_game = self.running_games.get()?.games.first()?;
        Some(steam_game_icon_request(running_game.app_id))
    }
}

fn game_activities<'library>(
    running_games: &'library SubscribedSnapshot<RunningSteamGames>,
    library_usage: &'library SteamLibraryUsage,
) -> Vec<GameActivity<'library>> {
    let library_bytes: u64 = library_entries(library_usage)
        .map(|entry| entry.installed_app.size_on_disk_bytes)
        .sum();
    let running_games: &[RunningSteamGame] = running_games
        .get()
        .map_or(&[], |running| running.games.as_slice());
    let mut activities: Vec<GameActivity<'library>> =
        entries_in_role(library_usage, SteamLibraryRole::Playable)
            .map(|entry| {
                let installed_game = InstalledGame {
                    installed_app: entry.installed_app,
                    folder_usage: entry.folder_usage,
                    library_share: library_share(entry.installed_app, library_bytes),
                };
                match running_games
                    .iter()
                    .find(|running_game| running_game.app_id == entry.installed_app.app_id)
                {
                    Some(running_game) => GameActivity::Running {
                        installed_game,
                        running_game,
                    },
                    None => GameActivity::Installed(installed_game),
                }
            })
            .collect();
    activities.sort_by_key(|activity| {
        let running_first = match activity {
            GameActivity::Running { .. } => 0,
            GameActivity::Installed(_) => 1,
        };
        (
            running_first,
            Reverse(activity.installed_game().installed_app.size_on_disk_bytes),
        )
    });
    activities
}
