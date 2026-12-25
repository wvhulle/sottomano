use super::group_menu_topic::GroupMenuTopic;
use crate::{hover_cards::IndicatorKey, indicator_group_identity::IndicatorGroupIdentity};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum GroupMenuPin {
    Group(IndicatorGroupIdentity),
    Item(IndicatorKey),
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
