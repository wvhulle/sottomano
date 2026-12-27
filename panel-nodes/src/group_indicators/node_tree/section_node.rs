use std::{
    fmt::{Display, Formatter, Result},
    ops::Index,
};

use sottomano_surfaces::{background_runtime::clock::Clock, hover_cards::hover_card_body::Section};
use sottomano_toml_config::Config;

use super::{Presence, panel_node::PanelNode};

pub struct SectionNode<Node, Group: PanelNode> {
    pub title: &'static str,
    pub presence: for<'node> fn(&'node Node, Group::ChildInput<'node>) -> Presence,
    pub draw: for<'node> fn(&'node Node, Group::ChildInput<'node>, &'node Config, Clock) -> Section,
}

impl<Node, Group: PanelNode> SectionNode<Node, Group> {
    #[must_use]
    pub fn listed(
        title: &'static str,
        draw: for<'node> fn(&'node Node, Group::ChildInput<'node>, &'node Config, Clock) -> Section,
    ) -> Self {
        Self {
            title,
            presence: |_node, _input| Presence::Listed,
            draw,
        }
    }
}

impl<Node, Group: PanelNode> Display for SectionNode<Node, Group> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        formatter.write_str(self.title)
    }
}

impl<Node, Group: PanelNode> Index<!> for SectionNode<Node, Group> {
    type Output = !;

    fn index(&self, key: !) -> &! {
        key
    }
}

impl<Node, Group: PanelNode> PanelNode for SectionNode<Node, Group> {
    type ChildKey = !;
    type Child = !;
    type ChildMessage = !;
    type ChildInput<'parent> = ();
    type Message = !;
}
