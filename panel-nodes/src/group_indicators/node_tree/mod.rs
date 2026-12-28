use corredo::{engagement::Engagement, popovers::MenuRowLayout};

mod bar_node;
pub mod bus_link;
pub mod cascade_entries;
pub mod child_node_views;
pub mod child_state;
pub mod group_node;
pub mod group_state;
pub mod hovered_card_target;
pub mod indicator_node;
pub mod listed_nodes;
pub mod menu_focus;
pub mod menu_groups;
pub mod menu_node;
pub mod node_action;
pub mod node_gesture;
pub mod node_state;
pub mod node_value;
pub mod panel_item;
pub mod panel_node;
pub mod press_states;
pub mod restored_states;
pub mod section_node;
pub mod state_changes;
#[cfg(test)]
mod toast_bell_tests;
pub mod toasting_state;
mod zone_node;

pub use sottomano_surfaces::shell_theme::alert_recovery::{AlertRecovery, RecoveryHighlight};

pub use self::{
    bar_node::{BarMessageRoute, BarNode, BarZone},
    bus_link::{BusConnectionChange, BusLink},
    cascade_entries::{CascadeGroup, GroupFilling},
    child_node_views::{GroupHeadline, HeadlineValue},
    child_state::ChildState,
    group_node::{GroupNode, KeyedGroupMessage},
    group_state::GroupState,
    hovered_card_target::hovered_card_target,
    indicator_node::{
        CardOffer, ChildEvent, IndicatorNode, KeyedChildEvent, replace_indicators,
        toasting_indicator,
    },
    listed_nodes::{ListedGroup, ListedIndicator, ListedMenu},
    menu_focus::{GroupFocus, MenuFocus, MenuPresence, NodeTarget, RowFocus},
    menu_groups::{
        MenuGroup, change_groups, renew_groups, settle_discovered_groups, share_state_change,
    },
    menu_node::{MenuNode, ZoneMenu},
    node_action::{NodeAction, NodeAlerts, RaisedAlert},
    node_gesture::{GestureResponse, NodeGesture, NodeGestures, PowerGlyph},
    node_state::{IndicatorState, NodeStateChange, NodeStateMessage, PinState, WatchSetting},
    node_value::{MissingCause, NodeValue, Presence},
    panel_item::PanelItem,
    press_states::{PressNode, PressOffer, PressStates},
    restored_states::RestoredStates,
    section_node::{IndexedSections, SectionNode},
    state_changes::{group_state_changed, indicator_state_changed},
    toasting_state::ToastingState,
    zone_node::{ZoneMessageRoute, ZoneNode},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeOpening {
    Closed,
    Opened,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Liveness {
    Open,
    Shown,
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawPlacement {
    PanelItem,
    IndicatorRow(MenuRowLayout),
    GroupRow(MenuRowLayout),
    Handle(Engagement),
}
