use std::time::{Duration, Instant};

use corredo::popovers::{NestedMenuAction, NestedMenuPresentation};
use iced::Task;
pub use sottomano_surfaces::menu_handles::{
    group_menu_topic::GroupMenuTopic,
    menu_pins::{GroupMenuPin, PanelPin, PanelPinDuration},
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, sqlite_singleton_flag},
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::menu_behaviour_indicators::MenuBehaviourIndicatorKey,
    menu_handles::node_key::NodeKey,
    node_paths::{IndicatorPath, group_paths::GroupPath},
};

use crate::{
    group_indicators::{
        group_expansion_state::{GroupExpansions, IndicatorGroupExpansionMessage},
        node_tree::{MenuFocus, NodeAction, NodeOpening},
    },
    group_menus::{
        group_menu_inspection::GroupMenuInspection,
        group_menu_presentation::{EmptyGroupListing, MenuBehaviour},
    },
};

pub mod sqlite_alert_watches;
pub mod sqlite_node_states;
pub use self::sqlite_node_states::StoredNodeStates;
pub mod sqlite_group_menu_presentation;
pub mod sqlite_panel_pins;

const MENU_SOURCE_LINGER: Duration = Duration::from_secs(30);

#[derive(Debug, Clone)]
pub enum GroupMenuMessage {
    Menu {
        menu: GroupMenuTopic,
        action: NestedMenuAction<NodeKey>,
    },
    InspectRow {
        menu: GroupMenuTopic,
        indicator: IndicatorPath,
    },
    Expansion {
        group: GroupPath,
        expansion: IndicatorGroupExpansionMessage,
    },
    SwitchBehaviour(MenuBehaviourIndicatorKey),
    PresentationLoaded(NestedMenuPresentation),
    EmptyGroupListingLoaded(EmptyGroupListing),
    Closed,
}

impl GroupMenuMessage {
    #[must_use]
    pub fn expand_group(group: GroupPath) -> Self {
        GroupMenuMessage::Expansion {
            group,
            expansion: IndicatorGroupExpansionMessage::Expand,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuTopicPresence {
    RecentlyOpen,
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenGroupMenu {
    pub topic: GroupMenuTopic,
    pub families: Vec<IndicatorGroupFamily>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupMenuOpening {
    Open(OpenGroupMenu),
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelItems {
    Present,
    Absent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HoveredNode {
    Nothing,
    Node(NodeKey),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ShownMenu {
    Closed,
    Open(GroupMenuTopic),
}

#[derive(Debug, Clone)]
struct RecentlyOpenMenu {
    menu: OpenGroupMenu,
    last_open_at: Instant,
}

pub struct NodeStates {
    pub expansions: GroupExpansions,
    pub presentation: NestedMenuPresentation,
    pub empty_group_listing: EmptyGroupListing,
    pub inspection: GroupMenuInspection,
    recently_open_menus: Vec<RecentlyOpenMenu>,
    shown_menu: ShownMenu,
    hovered: HoveredNode,
}

impl Default for NodeStates {
    fn default() -> Self {
        Self {
            expansions: GroupExpansions::default(),
            presentation: NestedMenuPresentation::default(),
            empty_group_listing: EmptyGroupListing::default(),
            inspection: GroupMenuInspection::default(),
            recently_open_menus: Vec::new(),
            shown_menu: ShownMenu::Closed,
            hovered: HoveredNode::Nothing,
        }
    }
}

impl NodeStates {
    pub fn load() -> Task<GroupMenuMessage> {
        Task::batch([
            Task::perform(
                sqlite_group_menu_presentation::load(),
                GroupMenuMessage::PresentationLoaded,
            ),
            Task::perform(
                sqlite_singleton_flag::load(EmptyGroupListing::default()),
                GroupMenuMessage::EmptyGroupListingLoaded,
            ),
        ])
    }

    pub fn track_open_menu(&mut self, opening: GroupMenuOpening, now: Instant) {
        self.recently_open_menus.retain(|recent| {
            !matches!(&opening, GroupMenuOpening::Open(menu) if menu.topic == recent.menu.topic)
                && now
                    .checked_duration_since(recent.last_open_at)
                    .expect("a menu was last open at an earlier shell clock reading")
                    < MENU_SOURCE_LINGER
        });
        match opening {
            GroupMenuOpening::Open(menu) => {
                self.shown_menu = ShownMenu::Open(menu.topic);
                self.recently_open_menus.push(RecentlyOpenMenu {
                    menu,
                    last_open_at: now,
                });
            }
            GroupMenuOpening::Closed => self.shown_menu = ShownMenu::Closed,
        }
    }

    #[must_use]
    pub fn topic_presence(&self, topic: GroupMenuTopic) -> MenuTopicPresence {
        if self
            .recently_open_menus
            .iter()
            .any(|recent| recent.menu.topic == topic)
        {
            MenuTopicPresence::RecentlyOpen
        } else {
            MenuTopicPresence::Closed
        }
    }

    pub fn track_hovered(&mut self, hovered: HoveredNode) {
        self.hovered = hovered;
    }

    pub fn close_topic_cascade(&mut self, menu: GroupMenuTopic) {
        self.inspection.close_topic(menu);
    }

    pub fn collapse_groups(&mut self) {
        self.expansions.collapse_all();
    }

    fn adopt_presentation(&mut self, presentation: NestedMenuPresentation) {
        self.presentation = presentation;
        self.inspection.adopt(presentation);
    }

    pub fn update(&mut self, message: GroupMenuMessage) -> NodeAction<GroupMenuMessage> {
        match message {
            GroupMenuMessage::Menu { menu, action } => {
                self.inspection.perform(menu, action);
                NodeAction::None
            }
            GroupMenuMessage::Expansion { group, expansion } => {
                self.expansions.update(group, expansion);
                NodeAction::None
            }
            GroupMenuMessage::SwitchBehaviour(key) => self.switch_behaviour(key),
            GroupMenuMessage::PresentationLoaded(presentation) => {
                self.adopt_presentation(presentation);
                NodeAction::None
            }
            GroupMenuMessage::EmptyGroupListingLoaded(empty_group_listing) => {
                self.empty_group_listing = empty_group_listing;
                NodeAction::None
            }
            GroupMenuMessage::InspectRow { menu, indicator } => {
                self.inspection.inspect_row(menu, indicator);
                NodeAction::None
            }
            GroupMenuMessage::Closed => {
                self.inspection.close();
                NodeAction::None
            }
        }
    }
}

impl NodeStates {
    #[must_use]
    pub const fn behaviour(&self) -> MenuBehaviour {
        MenuBehaviour {
            presentation: self.presentation,
            empty_group_listing: self.empty_group_listing,
        }
    }

    fn switch_behaviour(&mut self, key: MenuBehaviourIndicatorKey) -> NodeAction<GroupMenuMessage> {
        let presentation = match key {
            MenuBehaviourIndicatorKey::AccordionMenus => self.presentation.with_layout_toggled(),
            MenuBehaviourIndicatorKey::ClickToOpen => self.presentation.with_open_trigger_toggled(),
            MenuBehaviourIndicatorKey::SubmenuConnector => {
                self.presentation.with_submenu_connector_toggled()
            }
            MenuBehaviourIndicatorKey::KeepOneGroupOpen => {
                self.presentation.with_open_limit_toggled()
            }
            MenuBehaviourIndicatorKey::ShowEmptyGroups => {
                self.empty_group_listing = self.empty_group_listing.toggled();
                return NodeAction::Run(logged_failure_task(
                    "group menu empty groups: save".to_owned(),
                    sqlite_singleton_flag::save(self.empty_group_listing),
                ));
            }
        };
        self.adopt_presentation(presentation);
        NodeAction::Run(logged_failure_task(
            "group menu presentation: save".to_owned(),
            sqlite_group_menu_presentation::save(presentation),
        ))
    }

    #[must_use]
    pub fn focus(&self) -> MenuFocus {
        let ShownMenu::Open(topic) = self.shown_menu else {
            return MenuFocus::Closed;
        };
        if let Some(indicator) = self.inspection.inspected_indicator(topic) {
            return MenuFocus::Row(indicator.clone());
        }
        self.inspection
            .open_nodes(topic)
            .iter()
            .rev()
            .find_map(|node| match node {
                NodeKey::Group(group_key) => Some(MenuFocus::Group(group_key.clone())),
                NodeKey::Menu(_)
                | NodeKey::Row(_)
                | NodeKey::Section { .. }
                | NodeKey::MenuItem(_) => None,
            })
            .unwrap_or(MenuFocus::Menu(topic))
    }

    #[must_use]
    pub fn opening(&self, node: &NodeKey) -> NodeOpening {
        let ShownMenu::Open(topic) = self.shown_menu else {
            return NodeOpening::Closed;
        };
        let opened = match node {
            NodeKey::Menu(shown) => *shown == topic,
            NodeKey::Row(indicator) => {
                self.inspection.inspected_indicator(topic) == Some(indicator)
            }
            NodeKey::Group(_) | NodeKey::MenuItem(_) | NodeKey::Section { .. } => {
                self.inspection.open_nodes(topic).contains(node)
            }
        };
        if opened {
            NodeOpening::Opened
        } else {
            NodeOpening::Closed
        }
    }
}
