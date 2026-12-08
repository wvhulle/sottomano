use crate::group_indicators::toggle_control::SwitchPosition;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelGroupFraming {
    Joined,
    Disconnected,
}

impl PanelGroupFraming {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            PanelGroupFraming::Joined => PanelGroupFraming::Disconnected,
            PanelGroupFraming::Disconnected => PanelGroupFraming::Joined,
        }
    }
}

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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanelLayout {
    pub group_framing: PanelGroupFraming,
    pub group_collapsing: GroupCollapsing,
    pub float_offset_px: f32,
}

impl Default for PanelLayout {
    fn default() -> Self {
        Self {
            group_framing: PanelGroupFraming::Joined,
            group_collapsing: GroupCollapsing::OnFocusLoss,
            float_offset_px: 0.0,
        }
    }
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
