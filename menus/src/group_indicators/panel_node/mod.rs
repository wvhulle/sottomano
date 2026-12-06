mod erased_indicator;
use corredo::engagement::Engagement;
use iced::Subscription;
pub use sottomano_surfaces::menu_handles::node_key::NodeKey;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::hover_card_source_delivery::AlertLine,
    indicator_group_identity::NodeName, shell_theme::status_look::StatusLook,
};
use sottomano_toml_config::{Config, severity::Severity};

use crate::{
    group_indicators::{
        group_events::GroupToastRequests, indicator_drawing::NodeIcon,
        indicator_group_interaction::IndicatorGroupInteraction,
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

pub mod card_section;
pub mod erased_nodes;
pub mod group_alert_watch;
mod group_views;
pub mod indicator;
pub mod indicator_group;
pub mod indicator_views;
pub mod source_node;

pub use self::{
    card_section::{CardSection, ErasedSection, ReadingSection},
    erased_indicator::ErasedIndicator,
    erased_nodes::{
        DynGroup, DynIndicator, DynPanelNode, DynSection, ErasedNode, NodeRefresh, Presence,
    },
    group_views::ListedIndicator,
    indicator::{Absence, Held, Indicator, Press, Refresh, ValuePlace, ValueView},
    indicator_group::{ErasedGroup, GroupScroll, IndicatorGroup},
    source_node::SharedSource,
};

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
pub enum IconPlace {
    PanelItem,
    MenuRow(Engagement),
    Handle(Engagement),
}

pub trait PanelNode<'model> {
    type Message: Into<PanelMenusMessage> + Send + 'static;
    type Interaction: Into<IndicatorGroupInteraction> + Clone + 'model;
    type Child: Into<ErasedNode<'model>>;

    fn name(&self) -> NodeName;

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Absent
    }

    fn status(&self) -> StatusLook {
        StatusLook::default()
    }

    fn source(&self, _config: &Config) -> Subscription<Self::Message> {
        Subscription::none()
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Self::Child> {
        Vec::new()
    }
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
