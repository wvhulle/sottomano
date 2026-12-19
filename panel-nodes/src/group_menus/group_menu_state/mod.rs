use std::time::{Duration, Instant};

use corredo::popovers::{NestedMenuAction, NestedMenuPresentation};
use iced::Task;
pub use sottomano_surfaces::menu_handles::{
    group_menu_topic::GroupMenuTopic,
    menu_pins::{GroupMenuPin, PanelPin, PanelPinDuration},
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::logged_failure_task, clock::Clock, sqlite_singleton_flag,
    },
    hover_cards::IndicatorKey,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
    menu_handles::node_key::NodeKey,
    shell_theme::shell_layer_appearance::ShellLayer,
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        group_expansion_state::{GroupExpansions, IndicatorGroupExpansionMessage},
        node_tree::{GroupState, MenuFocus, NodeAction, NodeOpening, NodeStateMessage},
    },
    group_menus::{
        group_menu_inspection::GroupMenuInspection, group_menu_presentation::EmptyGroupListing,
    },
    layer_appearance_controls::{AppearanceMessage, LayerAppearanceControls},
};

mod family_topics;
pub mod sqlite_alert_watches;
pub mod sqlite_node_states;
pub use self::sqlite_node_states::StoredNodeStates;
pub mod sqlite_group_menu_presentation;
pub mod sqlite_panel_pins;

pub use family_topics::family_topic;

const MENU_SOURCE_LINGER: Duration = Duration::from_secs(30);

#[derive(Debug, Clone)]
pub enum GroupMenuMessage {
    Menu {
        menu: GroupMenuTopic,
        action: NestedMenuAction<NodeKey>,
    },
    InspectRow {
        menu: GroupMenuTopic,
        indicator: IndicatorKey,
    },
    Expansion {
        group: IndicatorGroupIdentity,
        expansion: IndicatorGroupExpansionMessage,
    },
    Appearance(AppearanceMessage),
    SettingsState(NodeStateMessage),
    BehaviourState(NodeStateMessage),
    PresentationLoaded(NestedMenuPresentation),
    SwitchPresentation(NestedMenuPresentation),
    EmptyGroupListingLoaded(EmptyGroupListing),
    ToggleEmptyGroupListing,
    Closed,
}

impl GroupMenuMessage {
    #[must_use]
    pub fn expand_group(group: IndicatorGroupIdentity) -> Self {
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
    pub settings_state: GroupState,
    pub behaviour_state: GroupState,
    pub layer: LayerAppearanceControls,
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
        let settings_state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::GroupMenuSettings,
        ));
        Self {
            layer: LayerAppearanceControls::new(ShellLayer::Menus, &settings_state),
            settings_state,
            behaviour_state: GroupState::from(IndicatorGroupIdentity::sole(
                IndicatorGroupFamily::GroupMenuBehaviour,
            )),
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
            LayerAppearanceControls::load(ShellLayer::Menus).map(GroupMenuMessage::Appearance),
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

    pub fn update(
        &mut self,
        message: GroupMenuMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<GroupMenuMessage> {
        match message {
            GroupMenuMessage::Menu { menu, action } => {
                self.inspection.perform(menu, action);
                NodeAction::None
            }
            GroupMenuMessage::Expansion { group, expansion } => {
                self.expansions.update(group, expansion);
                NodeAction::None
            }
            GroupMenuMessage::SettingsState(state_message) => self
                .settings_state
                .update(state_message)
                .map(GroupMenuMessage::SettingsState),
            GroupMenuMessage::BehaviourState(state_message) => self
                .behaviour_state
                .update(state_message)
                .map(GroupMenuMessage::BehaviourState),
            GroupMenuMessage::Appearance(appearance) => self
                .layer
                .update(appearance, config, clock, &self.settings_state)
                .map(GroupMenuMessage::Appearance),
            GroupMenuMessage::PresentationLoaded(presentation) => {
                self.adopt_presentation(presentation);
                NodeAction::None
            }
            GroupMenuMessage::SwitchPresentation(presentation) => {
                self.adopt_presentation(presentation);
                NodeAction::Run(logged_failure_task(
                    "group menu presentation: save".to_owned(),
                    sqlite_group_menu_presentation::save(presentation),
                ))
            }
            GroupMenuMessage::EmptyGroupListingLoaded(empty_group_listing) => {
                self.empty_group_listing = empty_group_listing;
                NodeAction::None
            }
            GroupMenuMessage::ToggleEmptyGroupListing => {
                self.empty_group_listing = self.empty_group_listing.toggled();
                NodeAction::Run(logged_failure_task(
                    "group menu empty groups: save".to_owned(),
                    sqlite_singleton_flag::save(self.empty_group_listing),
                ))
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
                NodeKey::Group(identity) => Some(MenuFocus::Group(identity.clone())),
                NodeKey::Menu(_)
                | NodeKey::Row(_)
                | NodeKey::Section { .. }
                | NodeKey::MenuItem(_)
                | NodeKey::LauncherSubmenu(_) => None,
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
            NodeKey::Group(_)
            | NodeKey::MenuItem(_)
            | NodeKey::LauncherSubmenu(_)
            | NodeKey::Section { .. } => self.inspection.open_nodes(topic).contains(node),
        };
        if opened {
            NodeOpening::Opened
        } else {
            NodeOpening::Closed
        }
    }
}
