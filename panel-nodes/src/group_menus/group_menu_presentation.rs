use corredo::popovers::{
    NestedMenuLayout, NestedMenuOpenTrigger, NestedMenuPresentation, OpenGroupLimit,
    SubmenuConnector,
};
use sottomano_surfaces::background_runtime::sqlite_singleton_flag::{
    SingletonFlag, SingletonFlagState,
};

use crate::group_indicators::toggle_control::SwitchPosition;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum EmptyGroupListing {
    #[default]
    Hidden,
    Shown,
}

impl EmptyGroupListing {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            EmptyGroupListing::Hidden => EmptyGroupListing::Shown,
            EmptyGroupListing::Shown => EmptyGroupListing::Hidden,
        }
    }
}

impl SingletonFlagState for EmptyGroupListing {
    const STORED_FLAG: SingletonFlag = SingletonFlag::EmptyMenuGroupsShown;
    const STORED_AS_SET: Self = EmptyGroupListing::Shown;
    const STORED_AS_CLEARED: Self = EmptyGroupListing::Hidden;
}

impl From<EmptyGroupListing> for SwitchPosition {
    fn from(empty_group_listing: EmptyGroupListing) -> Self {
        match empty_group_listing {
            EmptyGroupListing::Shown => SwitchPosition::On,
            EmptyGroupListing::Hidden => SwitchPosition::Off,
        }
    }
}

impl From<SubmenuConnector> for SwitchPosition {
    fn from(submenu_connector: SubmenuConnector) -> Self {
        match submenu_connector {
            SubmenuConnector::Shown => SwitchPosition::On,
            SubmenuConnector::Hidden => SwitchPosition::Off,
        }
    }
}

impl From<NestedMenuLayout> for SwitchPosition {
    fn from(layout: NestedMenuLayout) -> Self {
        match layout {
            NestedMenuLayout::Accordion => SwitchPosition::On,
            NestedMenuLayout::Cascading => SwitchPosition::Off,
        }
    }
}

impl From<NestedMenuOpenTrigger> for SwitchPosition {
    fn from(open_trigger: NestedMenuOpenTrigger) -> Self {
        match open_trigger {
            NestedMenuOpenTrigger::Press => SwitchPosition::On,
            NestedMenuOpenTrigger::Hover => SwitchPosition::Off,
        }
    }
}

impl From<OpenGroupLimit> for SwitchPosition {
    fn from(open_group_limit: OpenGroupLimit) -> Self {
        match open_group_limit {
            OpenGroupLimit::One => SwitchPosition::On,
            OpenGroupLimit::Several => SwitchPosition::Off,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MenuBehaviour {
    pub presentation: NestedMenuPresentation,
    pub empty_group_listing: EmptyGroupListing,
}
