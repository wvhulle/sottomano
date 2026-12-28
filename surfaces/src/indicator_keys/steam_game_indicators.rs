use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SteamGameIndicatorKey {
    RunningGame,
    Processes,
    InstallSize,
    ProtonDb,
    ControllerConfig,
    StorePage,
}

impl Display for SteamGameIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            SteamGameIndicatorKey::RunningGame => "Running game",
            SteamGameIndicatorKey::Processes => "Processes",
            SteamGameIndicatorKey::InstallSize => "Install size",
            SteamGameIndicatorKey::ProtonDb => "ProtonDB",
            SteamGameIndicatorKey::ControllerConfig => "Controller config",
            SteamGameIndicatorKey::StorePage => "Steam page",
        })
    }
}
