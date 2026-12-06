use sottomano_surfaces::indicator_group_identity::IndicatorGroupIdentity;

use corredo::transitions::ExpansionState;

use super::{
    GroupMenuPin, GroupMenuState, GroupMenuTopic, HoveredNode, PanelItems, ShownMenu,
    family_topics::stored_family_topic, stored_menu_pin,
};
use crate::{
    group_indicators::panel_node::{Liveness, NodeKey, NodeOpening},
    group_menus::group_menu_state::sqlite_panel_pins::{StoredGroupInstance, StoredGroupMenuPin},
};

impl GroupMenuState {
    #[must_use]
    pub fn panel_items_in(&self, topic: GroupMenuTopic) -> PanelItems {
        let holds_topic = |stored_family: &str| stored_family_topic(stored_family) == Some(topic);
        let mut panel_pins = self.pinned.iter();
        if panel_pins.any(|pin| {
            let (StoredGroupMenuPin::Group { group_family, .. }
            | StoredGroupMenuPin::Item { group_family, .. }) = pin;
            holds_topic(group_family)
        }) {
            PanelItems::Present
        } else {
            PanelItems::Absent
        }
    }

    #[must_use]
    pub fn panel_items_of(&self, group: &IndicatorGroupIdentity) -> PanelItems {
        let stored_family = <&'static str>::from(group.family);
        let stored_instance = StoredGroupInstance::from(&group.instance);
        let mut panel_pins = self.pinned.iter();
        if panel_pins.any(|pin| {
            let (StoredGroupMenuPin::Group {
                group_family,
                group_instance,
            }
            | StoredGroupMenuPin::Item {
                group_family,
                group_instance,
                ..
            }) = pin;
            group_family == stored_family && *group_instance == stored_instance
        }) {
            PanelItems::Present
        } else {
            PanelItems::Absent
        }
    }

    #[must_use]
    pub fn hovered_headline(&self, group: &IndicatorGroupIdentity) -> NodeOpening {
        match &self.hovered {
            HoveredNode::Node(NodeKey::Group(hovered_group)) if hovered_group == group => {
                NodeOpening::Opened
            }
            HoveredNode::Node(_) | HoveredNode::Nothing => NodeOpening::Closed,
        }
    }

    #[must_use]
    pub fn opening(&self, node: &NodeKey) -> NodeOpening {
        if let NodeKey::Row(_) = node
            && self.hovered == HoveredNode::Node(node.clone())
        {
            return NodeOpening::Opened;
        }
        let ShownMenu::Open(shown_topic) = self.shown_menu else {
            return match node {
                NodeKey::Menu(_)
                | NodeKey::Group(_)
                | NodeKey::Row(_)
                | NodeKey::Source { .. }
                | NodeKey::DbusMenuItem(_)
                | NodeKey::LauncherSubmenu(_) => NodeOpening::Closed,
            };
        };
        match node {
            NodeKey::Menu(topic) if *topic == shown_topic => NodeOpening::Opened,
            NodeKey::Group(_) | NodeKey::DbusMenuItem(_) | NodeKey::LauncherSubmenu(_)
                if self.inspection.open_nodes(shown_topic).contains(node) =>
            {
                NodeOpening::Opened
            }
            NodeKey::Row(indicator)
                if self.inspection.inspected_indicator(shown_topic) == Some(indicator) =>
            {
                NodeOpening::Opened
            }
            NodeKey::Menu(_)
            | NodeKey::Group(_)
            | NodeKey::Row(_)
            | NodeKey::Source { .. }
            | NodeKey::DbusMenuItem(_)
            | NodeKey::LauncherSubmenu(_) => NodeOpening::Closed,
        }
    }

    #[must_use]
    pub fn liveness(&self, node: &NodeKey) -> Liveness {
        if self.opening(node) == NodeOpening::Opened {
            return Liveness::Open;
        }
        match node {
            NodeKey::Menu(topic) => match self.panel_items_in(*topic) {
                PanelItems::Present => Liveness::LeadsToLive,
                PanelItems::Absent => Liveness::Closed,
            },
            NodeKey::Group(group) => {
                if self.expansions.state_of(group) == ExpansionState::Expanded {
                    Liveness::Open
                } else if self
                    .pinned
                    .contains(&stored_menu_pin(GroupMenuPin::Group(group.clone())))
                {
                    Liveness::Pinned
                } else if self.panel_items_of(group) == PanelItems::Present
                    || self.hovered_headline(group) == NodeOpening::Opened
                {
                    Liveness::LeadsToLive
                } else {
                    Liveness::Closed
                }
            }
            NodeKey::Row(indicator) => {
                if self
                    .pinned
                    .contains(&stored_menu_pin(GroupMenuPin::Item(indicator.clone())))
                {
                    Liveness::Pinned
                } else {
                    Liveness::Closed
                }
            }
            NodeKey::Source { .. } | NodeKey::DbusMenuItem(_) | NodeKey::LauncherSubmenu(_) => {
                Liveness::Closed
            }
        }
    }
}
