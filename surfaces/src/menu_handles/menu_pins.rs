use serde::{Deserialize, Serialize};

use super::{group_menu_topic::GroupMenuTopic, menu_group_keys::MediaGroupKey};
use crate::node_paths::{
    IndicatorPath, group_paths::GroupPath, media_paths::MediaIndicatorPath,
    session_paths::SessionIndicatorPath,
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
            GroupMenuPin::Group(GroupPath::Media(MediaGroupKey::Player(player)))
            | GroupMenuPin::Item(IndicatorPath::Media(MediaIndicatorPath::Player(player, _))) => {
                player.bus.clear();
            }
            GroupMenuPin::Item(IndicatorPath::Session(SessionIndicatorPath::Tray(tray_item))) => {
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
    pub menu: GroupMenuTopic,
    pub entry: GroupMenuPin,
    pub duration: PanelPinDuration,
}
