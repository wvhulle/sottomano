use std::{path::PathBuf, time::Duration};

use bytesize::ByteSize;
use sottomano_menus::{
    group_menus::group_menu_state::GroupMenuTopic,
    panel_menus::menu_routing::PanelMenusMessage,
    top_end_zone::{
        TopEndMessage,
        gaming_menu::{
            menu_routing::GamingMenuMessage,
            steam_downloads_group::SteamDownloadsMessage,
            steam_games_group::{
                SteamGamesMessage, library_groups::SteamGameMessage,
                protondb_rating::ProtonDbMessage,
            },
        },
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    delivery_cadence_drivers::{DeliveryCadence, PeriodicPolling},
    steam_client_files::{
        protondb_compatibility_summary::{
            ProtonDbCompatibility, ProtonDbSummary, ProtonDbTier, ReportConfidence,
        },
        steam_app_kinds::SteamAppKinds,
        steam_app_manifests::{InstalledSteamApp, SteamLibraryFolder},
        steam_content_activity::{SteamContentActivity, SteamContentEntry},
        steam_library_usage::{SteamLibraryFolderUsage, SteamLibraryUsage},
        steam_log_lines::SteamAppId,
    },
};
use sottomano_toml_config::{Config, screen_edges::Position};
use uom::si::{f64::InformationRate, information_rate::megabit_per_second};

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

const LIBRARY_FOLDER: &str = "/home/user/.local/share/Steam";
pub const INSTALLED_GAME_NAME: &str = "Stardew Valley";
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

fn installed_game() -> InstalledSteamApp {
    library_app(
        413_150,
        INSTALLED_GAME_NAME,
        ByteSize::mib(640),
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

fn polled_every(seconds: u64) -> DeliveryCadence {
    DeliveryCadence::PeriodicPolling(PeriodicPolling::every(Duration::from_secs(seconds)))
}

#[must_use]
pub fn seed(_clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: GroupMenuTopic::Gaming,
        position: Position::Top,
        families: vec![
            IndicatorGroupFamily::SteamDownloads,
            IndicatorGroupFamily::SteamGame,
            IndicatorGroupFamily::SteamTools,
        ],
        messages: vec![
            PanelMenusMessage::TopEnd(TopEndMessage::Gaming(GamingMenuMessage::SteamDownloads(
                SteamDownloadsMessage::ContentActivity(SnapshotDelivery::fixture_delivered(
                    Ok(SteamContentActivity {
                        download_rate: InformationRate::new::<megabit_per_second>(184.0),
                        entries: vec![SteamContentEntry::Downloading(downloading_game())],
                    }),
                    polled_every(2),
                )),
            ))),
            PanelMenusMessage::TopEnd(TopEndMessage::Gaming(GamingMenuMessage::SteamGames(
                SteamGamesMessage::LibraryUsage(SnapshotDelivery::fixture_delivered(
                    Ok(SteamLibraryUsage {
                        folders: vec![SteamLibraryFolderUsage {
                            library_folder: SteamLibraryFolder {
                                folder_path: PathBuf::from(LIBRARY_FOLDER),
                                installed_apps: vec![installed_game()],
                            },
                            free_bytes: ByteSize::gib(212).as_u64(),
                        }],
                        app_kinds: SteamAppKinds::default(),
                    }),
                    polled_every(30),
                )),
            ))),
        ],
    }
}

pub fn group(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}

pub fn on_hover(app_id: SteamAppId) -> Vec<PanelMenusMessage> {
    vec![PanelMenusMessage::TopEnd(TopEndMessage::Gaming(
        GamingMenuMessage::SteamGames(SteamGamesMessage::Game(
            app_id,
            SteamGameMessage::ProtonDb(ProtonDbMessage::Compatibility(
                SnapshotDelivery::single_read(Ok(ProtonDbCompatibility::Rated(ProtonDbSummary {
                    tier: ProtonDbTier::Platinum,
                    best_reported_tier: ProtonDbTier::Platinum,
                    trending_tier: ProtonDbTier::Platinum,
                    confidence: ReportConfidence::Strong,
                    score: 0.91,
                    total: 412,
                }))),
            )),
        )),
    ))]
}
