use sottomano_surfaces::{
    menu_handles::menu_pins::GroupMenuPin,
    node_paths::{IndicatorPath, group_paths::GroupPath},
};

use super::{Liveness, NodeOpening};
use crate::group_menus::group_menu_state::GroupMenuTopic;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeTarget {
    Row(IndicatorPath),
    Group(GroupPath),
}

impl From<&NodeTarget> for GroupPath {
    fn from(target: &NodeTarget) -> Self {
        match target {
            NodeTarget::Row(indicator_path) => indicator_path.into(),
            NodeTarget::Group(group_path) => group_path.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuFocus {
    Closed,
    Menu(GroupMenuTopic),
    Group(GroupPath),
    Row(IndicatorPath),
    PanelCard(GroupMenuPin),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RowFocus {
    #[default]
    Elsewhere,
    Focused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GroupFocus {
    pub group: MenuPresence,
    pub unfocused_rows: MenuPresence,
}

impl MenuFocus {
    fn topic(&self) -> Option<GroupMenuTopic> {
        match self {
            MenuFocus::Closed | MenuFocus::PanelCard(_) => None,
            MenuFocus::Menu(topic) => Some(*topic),
            MenuFocus::Group(group_path) => Some(group_path.into()),
            MenuFocus::Row(indicator_path) => Some((&GroupPath::from(indicator_path)).into()),
        }
    }

    #[must_use]
    pub fn focused_row_in(&self, group: &GroupPath) -> Option<&IndicatorPath> {
        match self {
            MenuFocus::Row(focused) | MenuFocus::PanelCard(GroupMenuPin::Item(focused)) => {
                (GroupPath::from(focused) == *group).then_some(focused)
            }
            MenuFocus::Closed
            | MenuFocus::Menu(_)
            | MenuFocus::Group(_)
            | MenuFocus::PanelCard(GroupMenuPin::Group(_)) => None,
        }
    }

    #[must_use]
    pub fn on_group(&self, group: &GroupPath) -> GroupFocus {
        match self {
            MenuFocus::Group(focused) if focused == group => GroupFocus {
                group: MenuPresence::Focused,
                unfocused_rows: MenuPresence::Expanded,
            },
            MenuFocus::PanelCard(GroupMenuPin::Group(focused)) if focused == group => GroupFocus {
                group: MenuPresence::Focused,
                unfocused_rows: MenuPresence::Hidden,
            },
            MenuFocus::Row(focused) if GroupPath::from(focused) == *group => GroupFocus {
                group: MenuPresence::Expanded,
                unfocused_rows: MenuPresence::Expanded,
            },
            focus if focus.topic() == Some(group.into()) => GroupFocus {
                group: MenuPresence::Shown,
                unfocused_rows: MenuPresence::Shown,
            },
            _ => GroupFocus::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MenuPresence {
    #[default]
    Hidden,
    Shown,
    Expanded,
    Focused,
}

impl MenuPresence {
    #[must_use]
    pub const fn opening(self) -> NodeOpening {
        match self {
            MenuPresence::Expanded | MenuPresence::Focused => NodeOpening::Opened,
            MenuPresence::Hidden | MenuPresence::Shown => NodeOpening::Closed,
        }
    }

    pub(super) const fn liveness(self, kept_on_panel: KeptOnPanel) -> Liveness {
        match (self, kept_on_panel) {
            (MenuPresence::Expanded | MenuPresence::Focused, _) => Liveness::Open,
            (MenuPresence::Shown, _) | (MenuPresence::Hidden, KeptOnPanel::Kept) => Liveness::Shown,
            (MenuPresence::Hidden, KeptOnPanel::Dropped) => Liveness::Closed,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum KeptOnPanel {
    Kept,
    Dropped,
}
