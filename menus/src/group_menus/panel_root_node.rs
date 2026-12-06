use iced::{Element, Subscription, widget::Space};
use sottomano_surfaces::background_runtime::clock::Clock;

use crate::{
    group_indicators::{
        indicator_group_content::{GroupEvent, GroupNode},
        panel_node::{
            NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode, card_node::CardNode,
            row_node::RowNode,
        },
    },
    group_menus::{group_menu_state::GroupMenuState, group_menu_view::TopicMenuNode},
    panel_menus::menu_routing::PanelMenusMessage,
};

type MenusBuilder<'model> = Box<dyn Fn() -> Vec<TopicMenuNode<'model>> + 'model>;

pub struct PanelRootNode<'model> {
    menus: MenusBuilder<'model>,
}

impl<'model> PanelRootNode<'model> {
    #[must_use]
    pub fn new(menus: impl Fn() -> Vec<TopicMenuNode<'model>> + 'model) -> Self {
        Self {
            menus: Box::new(menus),
        }
    }
}

pub enum TreeNode<'model> {
    Menu(TopicMenuNode<'model>),
    Group(GroupNode<'model>),
    Row(RowNode<'model>),
    Card(CardNode<'model>),
}

impl<'model> PanelNode<'model> for TreeNode<'model> {
    type Child = TreeNode<'model>;

    fn key(&self) -> NodeKey {
        match self {
            TreeNode::Menu(menu) => menu.key(),
            TreeNode::Group(group) => group.key(),
            TreeNode::Row(row) => row.key(),
            TreeNode::Card(card) => card.key(),
        }
    }

    fn sources(&self, clock: Clock) -> Subscription<PanelMenusMessage> {
        match self {
            TreeNode::Menu(menu) => menu.sources(clock),
            TreeNode::Group(group) => group.sources(clock),
            TreeNode::Row(row) => row.sources(clock),
            TreeNode::Card(card) => card.sources(clock),
        }
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        match self {
            TreeNode::Menu(menu) => menu.alerts(clock),
            TreeNode::Group(group) => group.alerts(clock),
            TreeNode::Row(row) => row.alerts(clock),
            TreeNode::Card(card) => card.alerts(clock),
        }
    }

    fn children(&self, clock: Clock) -> Vec<TreeNode<'model>> {
        match self {
            TreeNode::Menu(menu) => menu
                .children(clock)
                .into_iter()
                .map(TreeNode::Group)
                .collect(),
            TreeNode::Group(group) => group
                .children(clock)
                .into_iter()
                .map(TreeNode::Row)
                .collect(),
            TreeNode::Row(row) => row
                .children(clock)
                .into_iter()
                .map(TreeNode::Card)
                .collect(),
            TreeNode::Card(_) => Vec::new(),
        }
    }

    fn view(self, placement: NodePlacement, clock: Clock) -> Element<'model, GroupEvent> {
        match self {
            TreeNode::Menu(menu) => menu.view(placement, clock),
            TreeNode::Group(group) => group.view(placement, clock),
            TreeNode::Row(row) => row.view(placement, clock),
            TreeNode::Card(card) => card.view(placement, clock),
        }
    }

    fn opening(&self, group_menus: &GroupMenuState) -> NodeOpening {
        match self {
            TreeNode::Menu(menu) => menu.opening(group_menus),
            TreeNode::Group(group) => group.opening(group_menus),
            TreeNode::Row(row) => row.opening(group_menus),
            TreeNode::Card(card) => card.opening(group_menus),
        }
    }
}

impl<'model> PanelNode<'model> for PanelRootNode<'model> {
    type Child = TreeNode<'model>;

    fn key(&self) -> NodeKey {
        NodeKey::Panel
    }

    fn sources(&self, _clock: Clock) -> Subscription<PanelMenusMessage> {
        Subscription::none()
    }

    fn alerts(&self, _clock: Clock) -> NodeAlerts {
        NodeAlerts::default()
    }

    fn children(&self, _clock: Clock) -> Vec<TreeNode<'model>> {
        let menus = (self.menus)();
        let pinned_groups: Vec<TreeNode<'model>> = menus
            .iter()
            .flat_map(TopicMenuNode::pinned_groups)
            .map(TreeNode::Group)
            .collect();
        menus
            .into_iter()
            .map(TreeNode::Menu)
            .chain(pinned_groups)
            .collect()
    }

    fn view(self, _placement: NodePlacement, _clock: Clock) -> Element<'model, GroupEvent> {
        Space::new().into()
    }

    fn opening(&self, _group_menus: &GroupMenuState) -> NodeOpening {
        NodeOpening::Opened
    }
}
