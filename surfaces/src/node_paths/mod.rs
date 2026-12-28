use std::{
    any::Any,
    fmt::{self, Display, Formatter},
};

use serde::{Deserialize, Serialize};
use sottomano_system_readings::{
    desktop_windows_apps::desktop_entry_app_catalog::AppCategory,
    login_session_presence::session_power_actions::{ActionFamily, SessionAction},
};

pub use self::indicator_paths::IndicatorPath;
use self::{
    group_paths::{
        BottomEndGroupPath, BottomGroupPath, BottomStartGroupPath, TopCenterGroupPath,
        TopEndGroupPath, TopGroupPath, TopStartGroupPath,
    },
    indicator_paths::{
        BottomEndIndicatorPath, BottomIndicatorPath, BottomStartIndicatorPath,
        TopCenterIndicatorPath, TopEndIndicatorPath, TopIndicatorPath, TopStartIndicatorPath,
    },
};
use crate::{indicator_keys::child_identity::ChildIdentity, node_paths::group_paths::GroupPath};

pub mod agenda_paths;
pub mod display_paths;
pub mod gaming_paths;
pub mod group_identities;
pub mod group_paths;
pub mod hardware_paths;
pub mod home_paths;
pub mod indicator_paths;
pub mod media_paths;
pub mod network_paths;
pub mod services_paths;
pub mod session_paths;
pub mod settings_paths;
pub mod storage_paths;
pub mod virtualization_paths;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlacedChild<GroupKey, ChildKey> {
    pub group: GroupKey,
    pub child: ChildKey,
}

impl From<&IndicatorPath> for GroupPath {
    fn from(path: &IndicatorPath) -> Self {
        match path {
            IndicatorPath::Top(TopIndicatorPath::Start(TopStartIndicatorPath::Hardware(path))) => {
                GroupPath::Top(TopGroupPath::Start(TopStartGroupPath::Hardware(
                    path.into(),
                )))
            }
            IndicatorPath::Top(TopIndicatorPath::Start(TopStartIndicatorPath::Storage(path))) => {
                GroupPath::Top(TopGroupPath::Start(TopStartGroupPath::Storage(path.into())))
            }
            IndicatorPath::Top(TopIndicatorPath::Start(TopStartIndicatorPath::Network(path))) => {
                GroupPath::Top(TopGroupPath::Start(TopStartGroupPath::Network(path.into())))
            }
            IndicatorPath::Bottom(BottomIndicatorPath::End(BottomEndIndicatorPath::Services(
                path,
            ))) => GroupPath::Bottom(BottomGroupPath::End(BottomEndGroupPath::Services(
                path.into(),
            ))),
            IndicatorPath::Bottom(BottomIndicatorPath::End(
                BottomEndIndicatorPath::Virtualization(path),
            )) => GroupPath::Bottom(BottomGroupPath::End(BottomEndGroupPath::Virtualization(
                path.into(),
            ))),
            IndicatorPath::Top(TopIndicatorPath::End(TopEndIndicatorPath::Home(path))) => {
                GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Home(path.into())))
            }
            IndicatorPath::Top(TopIndicatorPath::End(TopEndIndicatorPath::Media(path))) => {
                GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Media(path.into())))
            }
            IndicatorPath::Top(TopIndicatorPath::End(TopEndIndicatorPath::Display(path))) => {
                GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Display(path.into())))
            }
            IndicatorPath::Top(TopIndicatorPath::End(TopEndIndicatorPath::Gaming(path))) => {
                GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Gaming(path.into())))
            }
            IndicatorPath::Bottom(BottomIndicatorPath::End(BottomEndIndicatorPath::Session(
                path,
            ))) => GroupPath::Bottom(BottomGroupPath::End(BottomEndGroupPath::Session(
                path.into(),
            ))),
            IndicatorPath::Top(TopIndicatorPath::Center(TopCenterIndicatorPath::Agenda(path))) => {
                GroupPath::Top(TopGroupPath::Center(TopCenterGroupPath::Agenda(
                    path.into(),
                )))
            }
            IndicatorPath::Bottom(BottomIndicatorPath::Start(
                BottomStartIndicatorPath::Settings(path),
            )) => GroupPath::Bottom(BottomGroupPath::Start(BottomStartGroupPath::Settings(
                path.into(),
            ))),
            IndicatorPath::Top(TopIndicatorPath::End(TopEndIndicatorPath::SessionPower(path))) => {
                path.group.into()
            }
            IndicatorPath::Bottom(BottomIndicatorPath::Start(
                BottomStartIndicatorPath::Applications(path),
            )) => path.group.into(),
        }
    }
}

impl<'path> From<&'path IndicatorPath> for &'path dyn ChildIdentity {
    fn from(path: &'path IndicatorPath) -> Self {
        match path {
            IndicatorPath::Top(TopIndicatorPath::Start(TopStartIndicatorPath::Hardware(path))) => {
                path.into()
            }
            IndicatorPath::Top(TopIndicatorPath::Start(TopStartIndicatorPath::Storage(path))) => {
                path.into()
            }
            IndicatorPath::Top(TopIndicatorPath::Start(TopStartIndicatorPath::Network(path))) => {
                path.into()
            }
            IndicatorPath::Bottom(BottomIndicatorPath::End(BottomEndIndicatorPath::Services(
                path,
            ))) => path.into(),
            IndicatorPath::Bottom(BottomIndicatorPath::End(
                BottomEndIndicatorPath::Virtualization(path),
            )) => path.into(),
            IndicatorPath::Top(TopIndicatorPath::End(TopEndIndicatorPath::Home(path))) => {
                path.into()
            }
            IndicatorPath::Top(TopIndicatorPath::End(TopEndIndicatorPath::Media(path))) => {
                path.into()
            }
            IndicatorPath::Top(TopIndicatorPath::End(TopEndIndicatorPath::Display(path))) => {
                path.into()
            }
            IndicatorPath::Top(TopIndicatorPath::End(TopEndIndicatorPath::Gaming(path))) => {
                path.into()
            }
            IndicatorPath::Bottom(BottomIndicatorPath::End(BottomEndIndicatorPath::Session(
                path,
            ))) => path.into(),
            IndicatorPath::Top(TopIndicatorPath::Center(TopCenterIndicatorPath::Agenda(path))) => {
                path.into()
            }
            IndicatorPath::Bottom(BottomIndicatorPath::Start(
                BottomStartIndicatorPath::Settings(path),
            )) => path.into(),
            IndicatorPath::Top(TopIndicatorPath::End(TopEndIndicatorPath::SessionPower(path))) => {
                &path.child
            }
            IndicatorPath::Bottom(BottomIndicatorPath::Start(
                BottomStartIndicatorPath::Applications(path),
            )) => &path.child,
        }
    }
}

impl IndicatorPath {
    #[must_use]
    pub fn placed<GroupKey: Clone, ChildKey: Clone>(group: &GroupKey, child: &ChildKey) -> Self
    where
        Self: From<PlacedChild<GroupKey, ChildKey>>,
    {
        Self::from(PlacedChild {
            group: group.clone(),
            child: child.clone(),
        })
    }

    #[must_use]
    pub fn typed_child<ChildKey: ChildIdentity>(&self) -> Option<&ChildKey> {
        let child: &dyn ChildIdentity = self.into();
        let child: &dyn Any = child;
        child.downcast_ref()
    }
}

impl Display for IndicatorPath {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let child: &dyn ChildIdentity = self.into();
        child.fmt(formatter)
    }
}

impl From<PlacedChild<ActionFamily, SessionAction>> for IndicatorPath {
    fn from(placed: PlacedChild<ActionFamily, SessionAction>) -> Self {
        IndicatorPath::Top(TopIndicatorPath::End(TopEndIndicatorPath::SessionPower(
            placed,
        )))
    }
}

impl From<PlacedChild<AppCategory, String>> for IndicatorPath {
    fn from(placed: PlacedChild<AppCategory, String>) -> Self {
        IndicatorPath::Bottom(BottomIndicatorPath::Start(
            BottomStartIndicatorPath::Applications(placed),
        ))
    }
}
