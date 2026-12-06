use std::iter::once;

use iced::Subscription;
use sottomano_menus::{
    group_indicators::{
        indicator_controls::IndicatorPinning,
        panel_node::{ErasedNode, Liveness, NodeAlerts, NodeKey, NodeOpening},
    },
    group_menus::group_menu_state::{GroupMenuTopic, NodeStates, family_topic},
    panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{IndicatorKey, hover_card_body::hover_card_source_delivery::AlertWatch},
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
    pub(crate) watch: AlertWatch,
    pub(crate) alerting: NodeAlerting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NodeAlerting {
    Raises,
    Silent,
}

enum ParentHeadline {
    Headline {
        key: NodeKey,
        hovering: NodeOpening,
        group_liveness: Liveness,
    },
    NoGroupParent,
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
        parent_headline: &ParentHeadline,
    ) -> Liveness {
        match (node, parent_headline) {
            (
                _,
                ParentHeadline::Headline {
                    key: headline,
                    hovering: NodeOpening::Opened,
                    ..
                },
            ) if headline == key => Liveness::Open,
            (
                _,
                ParentHeadline::Headline {
                    key: headline,
                    group_liveness: Liveness::Pinned,
                    ..
                },
            ) if headline == key => Liveness::Pinned,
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

    fn watch(&self, node: &ErasedNode<'model>, key: &NodeKey) -> AlertWatch {
        match (node, key) {
            (ErasedNode::Indicator(indicator), NodeKey::Row(indicator_key)) => self
                .node_states
                .watch_of(indicator_key, indicator.as_ref(), self.config),
            _ => AlertWatch::Unwatched,
        }
    }

    fn walked(
        &self,
        node: ErasedNode<'model>,
        key: NodeKey,
        parent: Liveness,
        parent_headline: &ParentHeadline,
    ) -> Vec<WalkedNode<'model>> {
        let liveness = self.liveness(&node, &key, parent_headline);
        let watch = self.watch(&node, &key);
        let children = match (&node, liveness) {
            (ErasedNode::Group(_), _)
            | (_, Liveness::Open | Liveness::Pinned | Liveness::LeadsToLive) => {
                node.children(self.config, self.clock)
            }
            (_, Liveness::Closed) => Vec::new(),
        };
        let child_headline = match &node {
            ErasedNode::Group(group) => ParentHeadline::Headline {
                key: NodeKey::Row(IndicatorKey {
                    group: group.identity(),
                    name: (&group.headline().name()).into(),
                }),
                hovering: self.node_states.hovered_headline(&group.identity()),
                group_liveness: liveness,
            },
            ErasedNode::Indicator(_) | ErasedNode::Section(_) | ErasedNode::Source(_) => {
                ParentHeadline::NoGroupParent
            }
        };
        let walked_children: Vec<WalkedNode<'model>> = children
            .into_iter()
            .flat_map(|child| {
                let child_key = child.key(&key);
                self.walked(child, child_key, liveness, &child_headline)
            })
            .collect();
        let child_contributes = walked_children
            .iter()
            .any(|walked| walked.contribution == NodeContribution::Contributes);
        let contribution = match (&node, liveness, watch) {
            (_, Liveness::Open | Liveness::Pinned, _)
            | (ErasedNode::Indicator(_), _, AlertWatch::Watched) => NodeContribution::Contributes,
            _ if parent == Liveness::Open => NodeContribution::Contributes,
            (ErasedNode::Group(_), _, _) if child_contributes => NodeContribution::Contributes,
            _ => NodeContribution::OnlyListed,
        };
        let alerting = match (&node, watch) {
            (ErasedNode::Indicator(_), AlertWatch::Watched) => NodeAlerting::Raises,
            _ => NodeAlerting::Silent,
        };
        once(WalkedNode {
            key,
            node,
            contribution,
            watch,
            alerting,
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

    fn walked_topic_nodes(&self, topic: GroupMenuTopic) -> Vec<WalkedNode<'_>> {
        let walk = self.panel_walk();
        let menu_key = NodeKey::Menu(topic);
        let menu_liveness = walk.node_states.liveness(&menu_key);
        self.topic_group_menu(topic)
            .group_children(self.clock)
            .into_iter()
            .flat_map(|group| {
                let group_key = group.key(&menu_key);
                walk.walked(
                    group,
                    group_key,
                    menu_liveness,
                    &ParentHeadline::NoGroupParent,
                )
            })
            .collect()
    }

    pub(crate) fn walked_panel_nodes(&self) -> Vec<WalkedNode<'_>> {
        composed_menu_topics()
            .flat_map(|topic| self.walked_topic_nodes(topic))
            .collect()
    }

    pub(crate) fn live_panel_sources(&self) -> Subscription<PanelMenusMessage> {
        Subscription::batch(
            composed_menu_topics()
                .map(|topic| self.topic_group_menu(topic).handle_source())
                .chain(
                    self.walked_panel_nodes()
                        .into_iter()
                        .filter(|walked| walked.contribution == NodeContribution::Contributes)
                        .map(|walked| walked.node.source(&self.config)),
                ),
        )
    }

    fn alerts_of<'model>(&'model self, walked: Vec<WalkedNode<'model>>) -> NodeAlerts {
        walked
            .into_iter()
            .filter(|walked| walked.alerting == NodeAlerting::Raises)
            .map(|walked| {
                walked
                    .node
                    .alerts(&walked.key, walked.watch, &self.config, self.clock)
            })
            .collect()
    }

    pub(crate) fn live_panel_alerts(&self) -> NodeAlerts {
        self.alerts_of(self.walked_panel_nodes())
    }

    pub(crate) fn topic_alerts(&self, topic: GroupMenuTopic) -> NodeAlerts {
        self.alerts_of(self.walked_topic_nodes(topic))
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
