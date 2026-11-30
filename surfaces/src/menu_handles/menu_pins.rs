use super::group_menu_topic::GroupMenuTopic;
use crate::{hover_cards::IndicatorKey, indicator_group_identity::IndicatorGroupIdentity};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupMenuPin {
    Group(IndicatorGroupIdentity),
    Item(IndicatorKey),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelPinDuration {
    Permanent,
    UntilAlertEnds,
    ForcedByConfig { setting_path: &'static str },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelPin {
    pub menu: GroupMenuTopic,
    pub entry: GroupMenuPin,
    pub duration: PanelPinDuration,
}
