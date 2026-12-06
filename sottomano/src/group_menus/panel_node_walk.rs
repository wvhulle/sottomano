use std::iter::once;

use sottomano_menus::group_indicators::panel_node::{BoxedNode, Liveness, NodeKey};
use sottomano_surfaces::background_runtime::clock::Clock;

use crate::{desktop_panels::composed_menu_topics, desktop_shell::DesktopShell};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NodeContribution {
    Contributes,
    OnlyListed,
}

pub(crate) struct WalkedNode<'model> {
    pub(crate) node: BoxedNode<'model>,
    pub(crate) contribution: NodeContribution,
}

pub(crate) fn walked_nodes<'model>(
    node: BoxedNode<'model>,
    parent: Liveness,
    clock: Clock,
) -> Vec<WalkedNode<'model>> {
    let liveness = node.liveness();
    let children = match liveness {
        Liveness::Open | Liveness::Pinned | Liveness::LeadsToLive => node.children(clock),
        Liveness::Closed => Vec::new(),
    };
    let contribution = match liveness {
        Liveness::Open | Liveness::Pinned => NodeContribution::Contributes,
        Liveness::LeadsToLive | Liveness::Closed if parent == Liveness::Open => {
            NodeContribution::Contributes
        }
        Liveness::LeadsToLive | Liveness::Closed => NodeContribution::OnlyListed,
    };
    once(WalkedNode { node, contribution })
        .chain(
            children
                .into_iter()
                .flat_map(|child| walked_nodes(child, liveness, clock)),
        )
        .collect()
}

impl DesktopShell {
    pub(crate) fn walked_panel_nodes(&self) -> Vec<WalkedNode<'_>> {
        composed_menu_topics()
            .flat_map(|topic| {
                walked_nodes(
                    Box::new(self.topic_group_menu(topic)),
                    Liveness::Open,
                    self.clock,
                )
            })
            .collect()
    }

    pub(crate) fn live_panel_nodes(&self) -> impl Iterator<Item = BoxedNode<'_>> {
        self.walked_panel_nodes()
            .into_iter()
            .filter(|walked| walked.contribution == NodeContribution::Contributes)
            .map(|walked| walked.node)
    }

    pub(crate) fn panel_node_with(&self, key: &NodeKey) -> Option<BoxedNode<'_>> {
        self.walked_panel_nodes()
            .into_iter()
            .map(|walked| walked.node)
            .find(|node| node.key() == *key)
    }
}
