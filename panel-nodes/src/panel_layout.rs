use sottomano_shell_themes::shell_appearance::PanelGroupFraming;
use sottomano_surfaces::background_runtime::sqlite_singleton_flag::{
    SingletonFlag, SingletonFlagState,
};

use crate::group_indicators::toggle_control::SwitchPosition;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupCollapsing {
    OnFocusLoss,
    StayExpanded,
}

impl GroupCollapsing {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            GroupCollapsing::OnFocusLoss => GroupCollapsing::StayExpanded,
            GroupCollapsing::StayExpanded => GroupCollapsing::OnFocusLoss,
        }
    }
}

impl SingletonFlagState for GroupCollapsing {
    const STORED_FLAG: SingletonFlag = SingletonFlag::PanelGroupsAutoCollapse;
    const STORED_AS_SET: Self = GroupCollapsing::OnFocusLoss;
    const STORED_AS_CLEARED: Self = GroupCollapsing::StayExpanded;
}

impl From<PanelGroupFraming> for SwitchPosition {
    fn from(group_framing: PanelGroupFraming) -> Self {
        match group_framing {
            PanelGroupFraming::Disconnected => SwitchPosition::On,
            PanelGroupFraming::Joined => SwitchPosition::Off,
        }
    }
}

impl From<GroupCollapsing> for SwitchPosition {
    fn from(group_collapsing: GroupCollapsing) -> Self {
        match group_collapsing {
            GroupCollapsing::StayExpanded => SwitchPosition::On,
            GroupCollapsing::OnFocusLoss => SwitchPosition::Off,
        }
    }
}
