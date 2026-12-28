use serde::{Deserialize, Serialize};
use sottomano_system_readings::steam_client_files::{
    steam_collections::SteamCollectionId, steam_log_lines::SteamAppId,
};

use super::{IndicatorPath, PlacedChild};
use crate::{
    indicator_keys::{
        child_identity::ChildIdentity,
        controller_discovery_indicators::ControllerDiscoveryIndicatorKey,
        controller_indicators::ControllerIndicatorKey,
        steam_game_indicators::SteamGameIndicatorKey,
        steam_library_indicators::{SteamAppKey, SteamCollectionKey, SteamDownloadIndicatorKey},
    },
    menu_handles::menu_group_keys::GamingGroupKey,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GamingIndicatorPath {
    Controller(String, ControllerIndicatorKey),
    ControllerDiscovery(ControllerDiscoveryIndicatorKey),
    SteamDownloads(SteamDownloadIndicatorKey),
    SteamGame(SteamAppId, SteamGameIndicatorKey),
    SteamTools(SteamAppKey),
    SteamCollection(SteamCollectionId, SteamAppKey),
    FilteredCollections(SteamCollectionKey),
}

impl From<&GamingIndicatorPath> for GamingGroupKey {
    fn from(path: &GamingIndicatorPath) -> Self {
        match path {
            GamingIndicatorPath::Controller(controller, _) => {
                GamingGroupKey::Controller(controller.clone())
            }
            GamingIndicatorPath::ControllerDiscovery(_) => GamingGroupKey::ControllerDiscovery,
            GamingIndicatorPath::SteamDownloads(_) => GamingGroupKey::SteamDownloads,
            GamingIndicatorPath::SteamGame(game, _) => GamingGroupKey::SteamGame(*game),
            GamingIndicatorPath::SteamTools(_) => GamingGroupKey::SteamTools,
            GamingIndicatorPath::SteamCollection(collection, _) => {
                GamingGroupKey::SteamCollection(collection.clone())
            }
            GamingIndicatorPath::FilteredCollections(_) => GamingGroupKey::FilteredCollections,
        }
    }
}

impl<'path> From<&'path GamingIndicatorPath> for &'path dyn ChildIdentity {
    fn from(path: &'path GamingIndicatorPath) -> Self {
        match path {
            GamingIndicatorPath::Controller(_, child) => child,
            GamingIndicatorPath::ControllerDiscovery(child) => child,
            GamingIndicatorPath::SteamDownloads(child) => child,
            GamingIndicatorPath::SteamGame(_, child) => child,
            GamingIndicatorPath::SteamTools(child)
            | GamingIndicatorPath::SteamCollection(_, child) => child,
            GamingIndicatorPath::FilteredCollections(child) => child,
        }
    }
}

impl From<PlacedChild<GamingGroupKey, ControllerIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<GamingGroupKey, ControllerIndicatorKey>) -> Self {
        let GamingGroupKey::Controller(controller) = placed.group else {
            unreachable!("these indicators belong to another group")
        };
        IndicatorPath::Gaming(GamingIndicatorPath::Controller(controller, placed.child))
    }
}

impl From<PlacedChild<GamingGroupKey, ControllerDiscoveryIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<GamingGroupKey, ControllerDiscoveryIndicatorKey>) -> Self {
        IndicatorPath::Gaming(GamingIndicatorPath::ControllerDiscovery(placed.child))
    }
}

impl From<PlacedChild<GamingGroupKey, SteamDownloadIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<GamingGroupKey, SteamDownloadIndicatorKey>) -> Self {
        IndicatorPath::Gaming(GamingIndicatorPath::SteamDownloads(placed.child))
    }
}

impl From<PlacedChild<GamingGroupKey, SteamGameIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<GamingGroupKey, SteamGameIndicatorKey>) -> Self {
        let GamingGroupKey::SteamGame(game) = placed.group else {
            unreachable!("these indicators belong to another group")
        };
        IndicatorPath::Gaming(GamingIndicatorPath::SteamGame(game, placed.child))
    }
}

impl From<PlacedChild<GamingGroupKey, SteamAppKey>> for IndicatorPath {
    fn from(placed: PlacedChild<GamingGroupKey, SteamAppKey>) -> Self {
        IndicatorPath::Gaming(match placed.group {
            GamingGroupKey::SteamTools => GamingIndicatorPath::SteamTools(placed.child),
            GamingGroupKey::SteamCollection(collection) => {
                GamingIndicatorPath::SteamCollection(collection, placed.child)
            }
            GamingGroupKey::Controller(_)
            | GamingGroupKey::ControllerDiscovery
            | GamingGroupKey::SteamDownloads
            | GamingGroupKey::SteamGame(_)
            | GamingGroupKey::FilteredCollections => {
                unreachable!("these indicators belong to another group")
            }
        })
    }
}

impl From<PlacedChild<GamingGroupKey, SteamCollectionKey>> for IndicatorPath {
    fn from(placed: PlacedChild<GamingGroupKey, SteamCollectionKey>) -> Self {
        IndicatorPath::Gaming(GamingIndicatorPath::FilteredCollections(placed.child))
    }
}
