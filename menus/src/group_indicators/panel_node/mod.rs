use std::{iter::once, rc::Rc};

use corredo::popovers::MenuRowLayout;
use iced::{Element, Subscription};
use sottomano_surfaces::background_runtime::clock::Clock;
pub use sottomano_surfaces::menu_handles::node_key::NodeKey;

pub type NodeSources<'model> = Rc<dyn Fn(&Config) -> Subscription<PanelMenusMessage> + 'model>;

#[must_use]
pub fn no_sources<'model>() -> NodeSources<'model> {
    Rc::new(|_| Subscription::none())
}
use sottomano_toml_config::{Config, screen_edges::Position, severity::Severity};

use crate::{
    group_indicators::indicator_group_content::{GroupEvent, GroupToastRequests},
    group_menus::group_menu_state::{GroupMenuPin, GroupMenuState},
    panel_menus::menu_routing::PanelMenusMessage,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeOpening {
    Closed,
    Opened,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodePlacement {
    OnPanel(Position),
    InMenu(MenuRowLayout),
    Card,
}

pub trait PanelNode<'model> {
    type Child: PanelNode<'model>;

    fn key(&self) -> NodeKey;

    fn sources(&self) -> Subscription<PanelMenusMessage>;

    fn alerts(&self, clock: Clock) -> NodeAlerts;

    fn children(&self) -> Vec<Self::Child>;

    fn view(self, placement: NodePlacement, clock: Clock) -> Element<'model, GroupEvent>;

    fn opening(&self, group_menus: &GroupMenuState) -> NodeOpening {
        group_menus.opening(&self.key())
    }
}

pub enum NoChildren {}

impl<'model> PanelNode<'model> for NoChildren {
    type Child = NoChildren;

    fn key(&self) -> NodeKey {
        match *self {}
    }

    fn sources(&self) -> Subscription<PanelMenusMessage> {
        match *self {}
    }

    fn alerts(&self, _clock: Clock) -> NodeAlerts {
        match *self {}
    }

    fn children(&self) -> Vec<Self::Child> {
        match *self {}
    }

    fn view(self, _placement: NodePlacement, _clock: Clock) -> Element<'model, GroupEvent> {
        match self {}
    }
}

pub fn live_sources<'model, Node: PanelNode<'model>>(
    node: &Node,
    group_menus: &GroupMenuState,
) -> Subscription<PanelMenusMessage> {
    match node.opening(group_menus) {
        NodeOpening::Closed => node.sources(),
        NodeOpening::Opened => Subscription::batch(
            once(node.sources()).chain(
                node.children()
                    .iter()
                    .map(|child| live_sources(child, group_menus)),
            ),
        ),
    }
}

pub fn live_alerts<'model, Node: PanelNode<'model>>(
    node: &Node,
    group_menus: &GroupMenuState,
    clock: Clock,
) -> NodeAlerts {
    match node.opening(group_menus) {
        NodeOpening::Closed => node.alerts(clock),
        NodeOpening::Opened => once(node.alerts(clock))
            .chain(
                node.children()
                    .iter()
                    .map(|child| live_alerts(child, group_menus, clock)),
            )
            .collect(),
    }
}

pub struct NodeAlerts {
    pub severity: Severity,
    pub toasts: GroupToastRequests,
    pub panel_raises: Vec<GroupMenuPin>,
}

impl Default for NodeAlerts {
    fn default() -> Self {
        Self {
            severity: Severity::Normal,
            toasts: GroupToastRequests::default(),
            panel_raises: Vec::new(),
        }
    }
}

impl FromIterator<NodeAlerts> for NodeAlerts {
    fn from_iter<Children: IntoIterator<Item = NodeAlerts>>(children: Children) -> Self {
        children
            .into_iter()
            .fold(NodeAlerts::default(), |mut collected, child| {
                collected.severity = collected.severity.max(child.severity);
                collected
                    .toasts
                    .ongoing_toasts
                    .extend(child.toasts.ongoing_toasts);
                collected.toasts.changes.extend(child.toasts.changes);
                collected.panel_raises.extend(child.panel_raises);
                collected
            })
    }
}

pub mod card_node;
pub mod row_node;

#[cfg(test)]
mod tests;
