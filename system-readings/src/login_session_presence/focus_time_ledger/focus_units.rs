use std::{
    borrow::Cow,
    fmt,
    path::{Path, PathBuf},
    str::FromStr,
};

use chrono::TimeDelta;
use sottomano_toml_config::panel_menus::agenda_menu::focus_session::FocusSessionConfig;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FocusUnit {
    App(String),
    Project(PathBuf),
    Site(String),
}

impl FocusUnit {
    #[must_use]
    pub fn label(&self) -> Cow<'_, str> {
        match self {
            FocusUnit::App(app_id) => Cow::Borrowed(app_id),
            FocusUnit::Project(root) => Cow::Owned(
                root.file_name()
                    .map_or_else(|| root.display(), |name| Path::new(name).display())
                    .to_string(),
            ),
            FocusUnit::Site(host) => Cow::Borrowed(host),
        }
    }

    #[must_use]
    pub fn kind_label(&self) -> &'static str {
        match self {
            FocusUnit::App(_) => "app",
            FocusUnit::Project(_) => "project",
            FocusUnit::Site(_) => "site",
        }
    }

    #[must_use]
    pub fn budget(&self, config: &FocusSessionConfig) -> DailyBudget {
        let configured_minutes = match self {
            FocusUnit::App(app_id) => config.app_daily_budget_minutes.get(app_id),
            FocusUnit::Project(root) => root
                .to_str()
                .and_then(|root_text| config.project_daily_budget_minutes.get(root_text)),
            FocusUnit::Site(host) => config.project_daily_budget_minutes.get(host),
        };
        match configured_minutes {
            Some(minutes) => DailyBudget::Limited(TimeDelta::minutes(i64::from(*minutes))),
            None => DailyBudget::Unlimited,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DailyBudget {
    Limited(TimeDelta),
    Unlimited,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    Active,
    Idle,
    Asleep,
    ScreenOff,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownPresence {
    pub presence_name: String,
}

impl fmt::Display for UnknownPresence {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "unknown presence state {}", self.presence_name)
    }
}

impl FromStr for Presence {
    type Err = UnknownPresence;

    fn from_str(stored: &str) -> Result<Self, UnknownPresence> {
        match stored {
            "active" => Ok(Presence::Active),
            "idle" => Ok(Presence::Idle),
            "asleep" => Ok(Presence::Asleep),
            "screen_off" => Ok(Presence::ScreenOff),
            _ => Err(UnknownPresence {
                presence_name: stored.to_owned(),
            }),
        }
    }
}

impl Presence {
    #[must_use]
    pub const fn stored_name(self) -> &'static str {
        match self {
            Presence::Active => "active",
            Presence::Idle => "idle",
            Presence::Asleep => "asleep",
            Presence::ScreenOff => "screen_off",
        }
    }
}
