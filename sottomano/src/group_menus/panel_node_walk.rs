use std::iter::once;

use iced::Subscription;
use sottomano_menus::{
    group_indicators::{
        indicator_controls::IndicatorPinning,
        panel_node::{ErasedNode, Liveness, NodeAlerts, NodeKey, NodeOpening},
    },
    group_menus::group_menu_state::{NodeStates, family_topic},
    panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::IndicatorKey,
    indicator_group_identity::IndicatorGroupIdentity,
};
use sottomano_toml_config::Config;

use crate::{desktop_panels::composed_menu_topics, desktop_shell::DesktopShell};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NodeContribution {
    Contributes,
    OnlyListed,
}

pub(crate) struct WalkedNode<'model> {
    pub(crate) key: NodeKey,
    pub(crate) node: ErasedNode<'model>,
    pub(crate) contribution: NodeContribution,
}

enum HoveredHeadline {
    Hovered(NodeKey),
    NotHovered,
}

struct PanelWalk<'model> {
    node_states: &'model NodeStates,
    config: &'model Config,
    clock: Clock,
}

impl<'model> PanelWalk<'model> {
    fn liveness(
        &self,
        node: &ErasedNode<'model>,
        key: &NodeKey,
        hovered_headline: &HoveredHeadline,
    ) -> Liveness {
        match (node, hovered_headline) {
            (_, HoveredHeadline::Hovered(headline)) if headline == key => Liveness::Open,
            (ErasedNode::Indicator(indicator), _)
                if matches!(
                    indicator.pinning(self.config),
                    IndicatorPinning::ForcedByConfig { .. }
                ) =>
            {
                Liveness::Pinned
            }
            _ => self.node_states.liveness(key),
        }
    }

    fn walked(
        &self,
        node: ErasedNode<'model>,
        key: NodeKey,
        parent: Liveness,
        hovered_headline: &HoveredHeadline,
    ) -> Vec<WalkedNode<'model>> {
        let liveness = self.liveness(&node, &key, hovered_headline);
        let children = match liveness {
            Liveness::Open | Liveness::Pinned | Liveness::LeadsToLive => {
                node.children(self.config, self.clock)
            }
            Liveness::Closed => Vec::new(),
        };
        let child_headline = match &node {
            ErasedNode::Group(group)
                if self.node_states.hovered_headline(&group.identity()) == NodeOpening::Opened =>
            {
                HoveredHeadline::Hovered(NodeKey::Row(IndicatorKey {
                    group: group.identity(),
                    name: (&group.headline().name()).into(),
                }))
            }
            ErasedNode::Group(_)
            | ErasedNode::Indicator(_)
            | ErasedNode::Section(_)
            | ErasedNode::Source(_) => HoveredHeadline::NotHovered,
        };
        let contribution = match liveness {
            Liveness::Open | Liveness::Pinned => NodeContribution::Contributes,
            Liveness::LeadsToLive | Liveness::Closed if parent == Liveness::Open => {
                NodeContribution::Contributes
            }
            Liveness::LeadsToLive | Liveness::Closed => NodeContribution::OnlyListed,
        };
        let walked_children: Vec<WalkedNode<'model>> = children
            .into_iter()
            .flat_map(|child| {
                let child_key = child.key(&key);
                self.walked(child, child_key, liveness, &child_headline)
            })
            .collect();
        once(WalkedNode {
            key,
            node,
            contribution,
        })
        .chain(walked_children)
        .collect()
    }
}

impl DesktopShell {
    fn panel_walk(&self) -> PanelWalk<'_> {
        PanelWalk {
            node_states: &self.panel_contents.group_menus,
            config: &self.config,
            clock: self.clock,
        }
    }

    pub(crate) fn walked_panel_nodes(&self) -> Vec<WalkedNode<'_>> {
        let walk = self.panel_walk();
        composed_menu_topics()
            .flat_map(|topic| {
                let menu_key = NodeKey::Menu(topic);
                let menu_liveness = walk.node_states.liveness(&menu_key);
                let groups = match menu_liveness {
                    Liveness::Open | Liveness::Pinned | Liveness::LeadsToLive => {
                        self.topic_group_menu(topic).group_children(self.clock)
                    }
                    Liveness::Closed => Vec::new(),
                };
                groups
                    .into_iter()
                    .flat_map(|group| {
                        let group_key = group.key(&menu_key);
                        walk.walked(
                            group,
                            group_key,
                            menu_liveness,
                            &HoveredHeadline::NotHovered,
                        )
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    fn live_panel_nodes(&self) -> impl Iterator<Item = WalkedNode<'_>> {
        self.walked_panel_nodes()
            .into_iter()
            .filter(|walked| walked.contribution == NodeContribution::Contributes)
    }

    pub(crate) fn live_panel_sources(&self) -> Subscription<PanelMenusMessage> {
        Subscription::batch(
            composed_menu_topics()
                .map(|topic| self.topic_group_menu(topic).handle_source())
                .chain(
                    self.live_panel_nodes()
                        .map(|walked| walked.node.source(&self.config)),
                ),
        )
    }

    pub(crate) fn live_panel_alerts(&self) -> NodeAlerts {
        composed_menu_topics()
            .map(|topic| self.topic_group_menu(topic).handle_alerts(self.clock))
            .chain(
                self.live_panel_nodes()
                    .map(|walked| walked.node.alerts(&walked.key, &self.config, self.clock)),
            )
            .collect()
    }

    pub(crate) fn panel_node_with(&self, key: &NodeKey) -> Option<ErasedNode<'_>> {
        let group_identity = owning_group(key)?;
        let topic = family_topic(group_identity.family);
        let menu_key = NodeKey::Menu(topic);
        self.topic_group_menu(topic)
            .group_children(self.clock)
            .into_iter()
            .find_map(|group| {
                let group_key = group.key(&menu_key);
                self.found_below(group, &group_key, key)
            })
    }

    fn found_below<'model>(
        &'model self,
        node: ErasedNode<'model>,
        node_key: &NodeKey,
        wanted: &NodeKey,
    ) -> Option<ErasedNode<'model>> {
        if node_key == wanted {
            return Some(node);
        }
        if owning_group(node_key) != owning_group(wanted) {
            return None;
        }
        node.children(&self.config, self.clock)
            .into_iter()
            .find_map(|child| {
                let child_key = child.key(node_key);
                self.found_below(child, &child_key, wanted)
            })
    }
}

fn owning_group(key: &NodeKey) -> Option<&IndicatorGroupIdentity> {
    match key {
        NodeKey::Group(group) => Some(group),
        NodeKey::Row(indicator) => Some(&indicator.group),
        NodeKey::Section { owner, .. } => owning_group(owner),
        NodeKey::Menu(_) | NodeKey::DbusMenuItem(_) | NodeKey::LauncherSubmenu(_) => None,
    }
}
