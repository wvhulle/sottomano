use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};
use sottomano_system_readings::steam_client_files::{
    steam_app_manifests::InstalledSteamApp,
    steam_collections::{SteamCollection, SteamCollectionId},
    steam_log_lines::SteamAppId,
};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SteamAppKey {
    pub app_name: String,
    pub app_id: SteamAppId,
}

impl From<&InstalledSteamApp> for SteamAppKey {
    fn from(installed_app: &InstalledSteamApp) -> Self {
        Self {
            app_name: installed_app.name.clone(),
            app_id: installed_app.app_id,
        }
    }
}

impl Display for SteamAppKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(&self.app_name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SteamCollectionKey {
    pub collection_name: String,
    pub collection_id: SteamCollectionId,
}

impl Display for SteamCollectionKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(&self.collection_name)
    }
}

impl From<&SteamCollection> for SteamCollectionKey {
    fn from(collection: &SteamCollection) -> Self {
        Self {
            collection_name: collection.name.clone(),
            collection_id: collection.collection_id.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SteamDownloadIndicatorKey {
    Rate,
    Entry(SteamAppKey),
    HiddenEntries,
}

impl Display for SteamDownloadIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self {
            SteamDownloadIndicatorKey::Rate => formatter.write_str("Download rate"),
            SteamDownloadIndicatorKey::Entry(app) => app.fmt(formatter),
            SteamDownloadIndicatorKey::HiddenEntries => formatter.write_str("More downloads"),
        }
    }
}
