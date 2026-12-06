use std::rc::Rc;

use corredo::popovers::MenuRowLayout;
use iced::{Element, Subscription};
pub use sottomano_surfaces::menu_handles::node_key::NodeKey;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::hover_card_source_delivery::{AlertLine, HoverCard},
};
use sottomano_toml_config::{Config, screen_edges::Position, severity::Severity};

use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::{GroupEvent, GroupToastRequests},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

pub mod row_node;
pub mod source_node;

pub type NodeSources<'model> = Rc<dyn Fn(&Config) -> Subscription<PanelMenusMessage> + 'model>;

#[must_use]
pub fn no_sources<'model>() -> NodeSources<'model> {
    Rc::new(|_| Subscription::none())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeOpening {
    Closed,
    Opened,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Liveness {
    Open,
    Pinned,
    LeadsToLive,
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodePlacement {
    OnPanel(Position),
    InMenu(MenuRowLayout),
}

pub type BoxedNode<'model> = Box<dyn PanelNode<'model> + 'model>;

pub trait PanelNode<'model> {
    fn key(&self) -> NodeKey;

    fn liveness(&self) -> Liveness;

    fn source(&self) -> Subscription<PanelMenusMessage> {
        Subscription::none()
    }

    fn alerts(&self, _clock: Clock) -> NodeAlerts {
        NodeAlerts::default()
    }

    fn children(&self, _clock: Clock) -> Vec<BoxedNode<'model>> {
        Vec::new()
    }

    fn hover_card(&self, _clock: Clock) -> Option<HoverCard> {
        None
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        IndicatorRefresh::Unrefreshable
    }

    fn view(self: Box<Self>, placement: NodePlacement, clock: Clock)
    -> Element<'model, GroupEvent>;
}

pub struct NodeAlerts {
    pub severity: Severity,
    pub toasts: GroupToastRequests,
    pub lines: Vec<AlertLine>,
}

impl Default for NodeAlerts {
    fn default() -> Self {
        Self {
            severity: Severity::Normal,
            toasts: GroupToastRequests::default(),
            lines: Vec::new(),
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
                collected.lines.extend(child.lines);
                collected
            })
    }
}
