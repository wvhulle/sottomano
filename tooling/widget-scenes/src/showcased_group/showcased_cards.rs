use sottomano_menus::{
    group_indicators::panel_node::{ErasedNode, NodeKey},
    group_menus::group_menu_state::NodeStates,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        CardHeader, HoverTarget, hover_card_body::hover_card_source_delivery::HoverCard,
    },
};
use sottomano_toml_config::Config;

use super::ShowcasedGroup;

impl ShowcasedGroup {
    pub fn described_hover_card(
        &self,
        target: &HoverTarget,
        config: &Config,
        group_menus: &NodeStates,
        clock: Clock,
    ) -> Option<HoverCard> {
        let indicator_card = target.node_key().and_then(|node_key| {
            self.group_nodes(config, clock)
                .into_iter()
                .find_map(|group| match group {
                    ErasedNode::Group(group) if NodeKey::Group(group.identity()) == node_key => {
                        group
                            .as_ref()
                            .handle_card(CardHeader::Unheaded, config, group_menus, clock)
                    }
                    ErasedNode::Group(group) => {
                        let group_key = NodeKey::Group(group.identity());
                        group.children(config, clock).into_iter().find_map(|child| {
                            if child.key(&group_key) != node_key {
                                return None;
                            }
                            let ErasedNode::Indicator(indicator) = child else {
                                return None;
                            };
                            let NodeKey::Row(indicator_key) = node_key.clone() else {
                                return None;
                            };
                            let watch =
                                group_menus.watch_of(&indicator_key, indicator.as_ref(), config);
                            indicator.card(
                                indicator.press_actions(config),
                                CardHeader::Unheaded,
                                indicator_key,
                                watch,
                                config,
                                clock,
                            )
                        })
                    }
                    ErasedNode::Indicator(_) | ErasedNode::Section(_) | ErasedNode::Source(_) => {
                        None
                    }
                })
        });
        if let Some(indicator_card) = indicator_card {
            return Some(match target {
                HoverTarget::Node(_) => HoverCard {
                    header: CardHeader::Unheaded,
                    ..indicator_card
                },
                _ => indicator_card,
            });
        }
        match self {
            ShowcasedGroup::BottomPanel(session) | ShowcasedGroup::WorkspaceSidebar(session) => {
                session.standalone_hover_card(target, config, clock)
            }
            _ => None,
        }
    }
}
