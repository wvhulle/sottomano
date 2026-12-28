use std::path::PathBuf;

use bytesize::ByteSize;
use chrono::{DateTime, Local};
use sottomano_panel_menus::{
    panel_bars::top_bar::TopBarMessage, panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_panel_nodes::group_indicators::node_tree::{ChildEvent, KeyedChildEvent};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::steam_game_indicators::SteamGameIndicatorKey,
    menu_handles::{menu_paths::MenuPath, zone_menu_keys::TopEndMenuKey},
};
use sottomano_system_ids::ProcessId;
use sottomano_system_readings::{
    self,
    steam_client_files::{
        protondb_compatibility_summary::{
            ProtonDbCompatibility, ProtonDbSummary, ProtonDbTier, ReportConfidence,
        },
        running_steam_games::{RunningSteamGame, RunningSteamGames, TrackedGameProcess},
        steam_app_kinds::SteamAppKinds,
        steam_app_manifests::{InstalledSteamApp, SteamLibraryFolder},
        steam_collections::{
            CollectionMembership, SteamCollection, SteamCollectionId, SteamCollections,
        },
        steam_content_activity::{SteamContentActivity, SteamContentEntry},
        steam_library_usage::{SteamLibraryFolderUsage, SteamLibraryUsage},
        steam_log_lines::SteamAppId,
    },
};
use sottomano_toml_config::{Config, screen_edges::Position};
use sottomano_top_end_zone::{
    TopEndMessage,
    gaming_menu::{
        menu_routing::GamingMenuMessage,
        steam_games_group::{SteamGameIndicatorMessage, SteamGameMessage},
    },
};
use uom::si::{f64::InformationRate, information_rate::megabit_per_second};

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

const LIBRARY_FOLDER: &str = "/home/user/.local/share/Steam";
pub const RUNNING_GAME_NAME: &str = "Stardew Valley";
pub const FAVORITE_GAME_NAME: &str = "Portal 2";
pub const DOWNLOADING_GAME_NAME: &str = "Hades II";

fn library_app(
    app_number: u32,
    name: &str,
    size: ByteSize,
    to_download: ByteSize,
    downloaded: ByteSize,
) -> InstalledSteamApp {
    InstalledSteamApp {
        app_id: SteamAppId { number: app_number },
        name: name.to_owned(),
        install_directory: PathBuf::from(LIBRARY_FOLDER)
            .join("steamapps/common")
            .join(name),
        size_on_disk_bytes: size.as_u64(),
        bytes_to_download: to_download.as_u64(),
        bytes_downloaded: downloaded.as_u64(),
    }
}

fn running_game() -> InstalledSteamApp {
    library_app(
        413_150,
        RUNNING_GAME_NAME,
        ByteSize::mib(640),
        ByteSize::b(0),
        ByteSize::b(0),
    )
}

fn favorite_game() -> InstalledSteamApp {
    library_app(
        620,
        FAVORITE_GAME_NAME,
        ByteSize::gib(12),
        ByteSize::b(0),
        ByteSize::b(0),
    )
}

fn downloading_game() -> InstalledSteamApp {
    library_app(
        1_145_350,
        DOWNLOADING_GAME_NAME,
        ByteSize::gib(4),
        ByteSize::gib(11),
        ByteSize::gib(4),
    )
}

#[must_use]
pub fn seed(clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: MenuPath::from(TopEndMenuKey::Gaming),
        position: Position::Top,
        families: vec![
            IndicatorGroupFamily::SteamDownloads,
            IndicatorGroupFamily::SteamGame,
            IndicatorGroupFamily::SteamCollection,
            IndicatorGroupFamily::SteamFilteredCollections,
            IndicatorGroupFamily::SteamTools,
        ],
        messages: vec![
            PanelMenusMessage::Top(TopBarMessage::End(TopEndMessage::Gaming(
                GamingMenuMessage::ContentActivity(Ok(SteamContentActivity {
                    download_rate: InformationRate::new::<megabit_per_second>(184.0),
                    entries: vec![SteamContentEntry::Downloading(downloading_game())],
                })),
            ))),
            PanelMenusMessage::Top(TopBarMessage::End(TopEndMessage::Gaming(
                GamingMenuMessage::LibraryUsage(Ok(SteamLibraryUsage {
                    folders: vec![SteamLibraryFolderUsage {
                        library_folder: SteamLibraryFolder {
                            folder_path: PathBuf::from(LIBRARY_FOLDER),
                            installed_apps: vec![favorite_game(), running_game()],
                        },
                        free_bytes: ByteSize::gib(212).as_u64(),
                    }],
                    app_kinds: SteamAppKinds::default(),
                })),
            ))),
            PanelMenusMessage::Top(TopBarMessage::End(TopEndMessage::Gaming(
                GamingMenuMessage::RunningGames(Ok(RunningSteamGames {
                    games: vec![RunningSteamGame {
                        app_id: running_game().app_id,
                        launched_at: DateTime::<Local>::from(clock.wall).naive_local(),
                        tracked_processes: vec![TrackedGameProcess {
                            process_id: ProcessId::known(48_120),
                            command_name: "StardewValley".to_owned(),
                        }],
                        installed_app: running_game(),
                    }],
                })),
            ))),
            PanelMenusMessage::Top(TopBarMessage::End(TopEndMessage::Gaming(
                GamingMenuMessage::Collections(Ok(SteamCollections {
                    collections: vec![
                        SteamCollection {
                            collection_id: SteamCollectionId::from("favorite".to_owned()),
                            name: "Favorites".to_owned(),
                            membership: CollectionMembership::HandPicked(vec![
                                favorite_game().app_id,
                            ]),
                        },
                        SteamCollection {
                            collection_id: SteamCollectionId::from("uc-strategy".to_owned()),
                            name: "Strategy".to_owned(),
                            membership: CollectionMembership::Filtered,
                        },
                    ],
                })),
            ))),
        ],
    }
}

pub fn group(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}

pub fn on_hover(app_id: SteamAppId) -> Vec<PanelMenusMessage> {
    vec![PanelMenusMessage::Top(TopBarMessage::End(
        TopEndMessage::Gaming(GamingMenuMessage::SteamGame(
            app_id,
            SteamGameMessage::Indicator(KeyedChildEvent {
                key: SteamGameIndicatorKey::ProtonDb,
                event: ChildEvent::Node(SteamGameIndicatorMessage::Compatibility(Ok(
                    ProtonDbCompatibility::Rated(ProtonDbSummary {
                        tier: ProtonDbTier::Platinum,
                        best_reported_tier: ProtonDbTier::Platinum,
                        trending_tier: ProtonDbTier::Platinum,
                        confidence: ReportConfidence::Strong,
                        score: 0.91,
                        total: 412,
                    }),
                ))),
            }),
        )),
    ))]
}
