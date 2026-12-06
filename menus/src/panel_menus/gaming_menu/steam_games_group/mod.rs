use self::library_groups::{SteamGame, SteamTools};
mod library_groups;

use self::steam_tools::sorted_tools;
use crate::group_indicators::panel_node::{ErasedGroup, ErasedNode};

mod game_processes;
mod install_size;
mod protondb_rating;
mod running_game;
mod steam_pages;
mod steam_tools;

use std::{cmp::Reverse, collections::BTreeMap};

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{logged_failure_task, snapshot_subscription},
        clock::Clock,
    },
    icon_catalog::drawable_icon_catalog::IconCatalog,
};
use sottomano_system_commands::steam_client_pages::{SteamClientPage, open_steam_client_page};
use sottomano_system_readings::{
    SnapshotDelivery,
    steam_client_files::{
        protondb_compatibility_summary::ProtonDbCompatibility,
        running_steam_games::{RunningSteamGame, RunningSteamGames},
        steam_app_kinds::SteamLibraryRole,
        steam_app_manifests::InstalledSteamApp,
        steam_library_usage::{SteamLibraryFolderUsage, SteamLibraryUsage},
        steam_log_lines::SteamAppId,
    },
    theme_icons::icon_requests::{IconRequest, window_theme_icon_request},
};
use uom::si::{f64::Ratio, ratio::ratio};

use crate::group_indicators::{
    indicator_drawing::NodeIcon, subscribed_snapshot::SubscribedSnapshot,
};

fn steam_game_icon_request(app_id: SteamAppId) -> IconRequest {
    window_theme_icon_request(&format!("steam_icon_{}", app_id.number))
}

fn steam_game_icon(icon_catalog: &IconCatalog, app_id: SteamAppId) -> NodeIcon {
    icon_catalog
        .drawable_icon(&steam_game_icon_request(app_id))
        .map_or(NodeIcon::Absent, |drawable_icon| {
            NodeIcon::Image(drawable_icon.handle.clone())
        })
}

#[derive(Debug)]
pub enum SteamGamesMessage {
    RunningGames(SnapshotDelivery<RunningSteamGames>),
    LibraryUsage(SnapshotDelivery<SteamLibraryUsage>),
    CompatibilityFetched(SteamAppId, SnapshotDelivery<ProtonDbCompatibility>),
}

#[derive(Debug, Clone, Copy)]
pub enum SteamGamesInteraction {
    OpenPage(SteamClientPage),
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
    const fn installed_game(&self) -> &InstalledGame<'_> {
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

#[derive(Default)]
pub struct SteamGamesGroup {
    running_games: SubscribedSnapshot<RunningSteamGames>,
    library_usage: SubscribedSnapshot<SteamLibraryUsage>,
    compatibility_summaries: BTreeMap<SteamAppId, SubscribedSnapshot<ProtonDbCompatibility>>,
}

impl SteamGamesGroup {
    pub fn subscription() -> Subscription<SteamGamesMessage> {
        Subscription::batch([
            snapshot_subscription::<RunningSteamGames>(()).map(SteamGamesMessage::RunningGames),
            snapshot_subscription::<SteamLibraryUsage>(()).map(SteamGamesMessage::LibraryUsage),
        ])
    }

    pub fn update(&mut self, message: SteamGamesMessage, clock: Clock) -> Task<SteamGamesMessage> {
        match message {
            SteamGamesMessage::RunningGames(delivery) => {
                self.running_games.receive(delivery, clock);
            }
            SteamGamesMessage::LibraryUsage(delivery) => {
                self.library_usage.receive(delivery, clock);
            }
            SteamGamesMessage::CompatibilityFetched(app_id, delivery) => {
                self.compatibility_summaries
                    .entry(app_id)
                    .or_default()
                    .receive(delivery, clock);
            }
        }
        Task::none()
    }

    pub fn interact(&mut self, interaction: SteamGamesInteraction) -> Task<SteamGamesMessage> {
        match interaction {
            SteamGamesInteraction::OpenPage(page) => logged_failure_task(
                format!("open Steam page {page:?}"),
                open_steam_client_page(page),
            ),
        }
    }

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

    fn game_activities<'library>(
        &'library self,
        library_usage: &'library SteamLibraryUsage,
    ) -> Vec<GameActivity<'library>> {
        let library_bytes: u64 = library_entries(library_usage)
            .map(|entry| entry.installed_app.size_on_disk_bytes)
            .sum();
        let running_games: &[RunningSteamGame] = self
            .running_games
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
}

impl SteamGamesGroup {
    #[must_use]
    pub fn group_nodes<'model>(
        &'model self,
        icon_catalog: &'model IconCatalog,
    ) -> Vec<ErasedNode<'model>> {
        let Some(library_usage) = self.library_usage.get() else {
            return Vec::new();
        };
        let tools_group = (!sorted_tools(library_usage).is_empty())
            .then(|| ErasedGroup(SteamTools { library_usage }).into());
        self.game_activities(library_usage)
            .into_iter()
            .map(|activity| {
                ErasedGroup(SteamGame {
                    steam_games: self,
                    activity,
                    icon_catalog,
                })
                .into()
            })
            .chain(tools_group)
            .collect()
    }
}
