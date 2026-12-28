use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MenuBehaviourIndicatorKey {
    AccordionMenus,
    ClickToOpen,
    SubmenuConnector,
    ShowEmptyGroups,
    KeepOneGroupOpen,
}

impl MenuBehaviourIndicatorKey {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            MenuBehaviourIndicatorKey::AccordionMenus => "Accordion menus",
            MenuBehaviourIndicatorKey::ClickToOpen => "Click to open menus",
            MenuBehaviourIndicatorKey::SubmenuConnector => "Submenu connector",
            MenuBehaviourIndicatorKey::ShowEmptyGroups => "Show empty groups",
            MenuBehaviourIndicatorKey::KeepOneGroupOpen => "Keep one group open",
        }
    }
}

impl Display for MenuBehaviourIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(self.title())
    }
}
