use sottomano_surfaces::window_list::{WindowRowLayout, WindowTitleLength};

use super::{GroupCollapsing, PanelGroupFraming};
use crate::group_indicators::toggle_control::SwitchPosition;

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

impl From<WindowRowLayout> for SwitchPosition {
    fn from(window_row_layout: WindowRowLayout) -> Self {
        match window_row_layout {
            WindowRowLayout::GroupedByLocation => SwitchPosition::On,
            WindowRowLayout::Flat => SwitchPosition::Off,
        }
    }
}

impl From<WindowTitleLength> for SwitchPosition {
    fn from(window_title_length: WindowTitleLength) -> Self {
        match window_title_length {
            WindowTitleLength::Capped => SwitchPosition::On,
            WindowTitleLength::Full => SwitchPosition::Off,
        }
    }
}
