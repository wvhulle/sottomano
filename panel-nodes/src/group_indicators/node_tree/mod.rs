use corredo::{engagement::Engagement, popovers::MenuRowLayout};
use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_key::NodeName,
};
use sottomano_toml_config::Config;

pub mod bus_link;
pub mod cascade_entries;
pub mod child_node_views;
pub mod child_nodes;
pub mod child_state;
pub mod group_node;
pub mod hovered_card_key;
pub mod indicator_node;
pub mod menu_groups;
pub mod node_action;
pub mod node_gesture;
pub mod node_state;
pub mod node_value;
pub mod panel_item;
pub mod panel_node;
pub mod press_states;
pub mod restored_states;
pub mod section_node;
#[cfg(test)]
mod toast_bell_tests;

pub use sottomano_surfaces::shell_theme::alert_recovery::{AlertRecovery, RecoveryHighlight};

pub use self::{
    bus_link::{BusConnectionChange, BusLink},
    cascade_entries::CascadeGroup,
    child_node_views::{GroupHeadline, HeadlineValue},
    child_nodes::{ChildEntry, ChildNodes},
    child_state::ChildState,
    group_node::GroupNode,
    hovered_card_key::hovered_card_key,
    indicator_node::{CardOffer, ChildEvent, IndicatorNode, KeyedChildEvent},
    menu_groups::{MenuGroup, MenuGroups},
    node_action::{NodeAction, NodeAlerts},
    node_gesture::{GestureResponse, NodeGesture, NodeGestures, PowerGlyph},
    node_state::{
        AddressedChange, GroupState, IndicatorState, MenuFocus, MenuPresence, NodeStateChange,
        NodeStateMessage, NodeTarget, PinState, ToastingState, WatchSetting,
    },
    node_value::{MissingCause, NodeValue, Presence},
    panel_item::PanelItem,
    press_states::{PressNode, PressOffer, PressStates},
    restored_states::RestoredStates,
    section_node::{IndexedSections, SectionNode},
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

pub trait PanelNode {
    type Message: Clone + Send + 'static;
    type FromParent<'parent>: Copy
    where
        Self: 'parent;
    type ParentState<'parent>: Copy
    where
        Self: 'parent;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, Self::Message>;

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, Self::Message> {
        NodeGestures::default()
    }

    fn update(
        &mut self,
        message: Self::Message,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<Self::Message>;

    fn subscription(
        &self,
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<Self::Message> {
        Subscription::none()
    }
}

pub trait CardedNode: PanelNode {
    fn name(&self) -> NodeName;

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> HoverCard;
}
