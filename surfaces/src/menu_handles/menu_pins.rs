use serde::{Deserialize, Serialize};

use super::menu_group_keys::MediaGroupKey;
use crate::{
    menu_handles::menu_paths::MenuPath,
    node_paths::{
        IndicatorPath,
        group_paths::{GroupPath, TopEndGroupPath, TopGroupPath},
        indicator_paths::{
            BottomEndIndicatorPath, BottomIndicatorPath, TopEndIndicatorPath, TopIndicatorPath,
        },
        media_paths::MediaIndicatorPath,
        session_paths::SessionIndicatorPath,
    },
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GroupMenuPin {
    Group(GroupPath),
    Item(IndicatorPath),
}

impl GroupMenuPin {
    #[must_use]
    pub fn remembered(&self) -> Self {
        let mut remembered = self.clone();
        match &mut remembered {
            GroupMenuPin::Group(GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Media(
                MediaGroupKey::Player(player),
            ))))
            | GroupMenuPin::Item(IndicatorPath::Top(TopIndicatorPath::End(
                TopEndIndicatorPath::Media(MediaIndicatorPath::Player(player, _)),
            ))) => {
                player.bus.clear();
            }
            GroupMenuPin::Item(IndicatorPath::Bottom(BottomIndicatorPath::End(
                BottomEndIndicatorPath::Session(SessionIndicatorPath::Tray(tray_item)),
            ))) => {
                tray_item.address.clear();
            }
            GroupMenuPin::Group(_) | GroupMenuPin::Item(_) => {}
        }
        remembered
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PanelPinDuration {
    Permanent,
    ForcedByConfig { setting_path: &'static str },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PanelPin {
    pub menu: MenuPath,
    pub entry: GroupMenuPin,
    pub duration: PanelPinDuration,
}
