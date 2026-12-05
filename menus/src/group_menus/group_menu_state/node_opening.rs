use sottomano_surfaces::indicator_group_identity::IndicatorGroupIdentity;

use super::{
    GroupMenuState, GroupMenuTopic, PanelItems, ShownMenu, family_topics::stored_family_topic,
};
use crate::{
    group_indicators::panel_node::{NodeKey, NodeOpening},
    group_menus::sqlite_panel_pins::{StoredGroupInstance, StoredGroupMenuPin},
};

impl GroupMenuState {
    #[must_use]
    pub fn panel_items_in(&self, topic: GroupMenuTopic) -> PanelItems {
        let holds_topic = |stored_family: &str| stored_family_topic(stored_family) == Some(topic);
        let mut panel_pins = self.pinned.iter().chain(&self.panel_raises);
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
        let mut panel_pins = self.pinned.iter().chain(&self.panel_raises);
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
    pub fn opening(&self, node: &NodeKey) -> NodeOpening {
        let ShownMenu::Open(shown_topic) = self.shown_menu else {
            return match node {
                NodeKey::Panel => NodeOpening::Opened,
                NodeKey::Menu(_)
                | NodeKey::Group(_)
                | NodeKey::Row(_)
                | NodeKey::Card(_)
                | NodeKey::DbusMenuItem(_)
                | NodeKey::LauncherSubmenu(_) => NodeOpening::Closed,
            };
        };
        match node {
            NodeKey::Panel => NodeOpening::Opened,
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
            | NodeKey::Card(_)
            | NodeKey::DbusMenuItem(_)
            | NodeKey::LauncherSubmenu(_) => NodeOpening::Closed,
        }
    }
}
