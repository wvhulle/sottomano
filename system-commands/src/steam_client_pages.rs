use sottomano_compositor_model::program_launches::ProgramLaunch;
use sottomano_system_readings::steam_client_files::{
    steam_collections::SteamCollectionId, steam_log_lines::SteamAppId,
};

const STEAM_LAUNCHER: &str = "steam";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SteamClientPage {
    Downloads,
    GameDetails(SteamAppId),
    ControllerConfiguration(SteamAppId),
}

impl SteamClientPage {
    fn steam_url(self) -> String {
        match self {
            SteamClientPage::Downloads => "steam://open/downloads".to_owned(),
            SteamClientPage::GameDetails(app_id) => {
                format!("steam://nav/games/details/{}", app_id.number)
            }
            SteamClientPage::ControllerConfiguration(app_id) => {
                format!("steam://controllerconfig/{}", app_id.number)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamCollectionPage {
    pub collection_id: SteamCollectionId,
}

impl From<SteamCollectionPage> for ProgramLaunch {
    fn from(page: SteamCollectionPage) -> Self {
        ProgramLaunch::new(
            STEAM_LAUNCHER,
            [format!(
                "steam://open/library/collection/{}",
                page.collection_id
            )],
        )
    }
}

impl From<SteamClientPage> for ProgramLaunch {
    fn from(page: SteamClientPage) -> Self {
        ProgramLaunch::new(STEAM_LAUNCHER, [page.steam_url()])
    }
}
