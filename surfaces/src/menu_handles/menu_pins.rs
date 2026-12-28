use super::group_menu_topic::GroupMenuTopic;
use crate::node_paths::{IndicatorPath, group_paths::GroupPath};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum GroupMenuPin {
    Group(GroupPath),
    Item(IndicatorPath),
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
