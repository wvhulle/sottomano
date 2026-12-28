use sottomano_surfaces::{hover_cards::HoverTarget, menu_handles::node_key::NodeKey};

use super::NodeTarget;

#[must_use]
pub fn hovered_card_target(target: &HoverTarget) -> Option<NodeTarget> {
    match target.node_key()? {
        NodeKey::Row(indicator_key) => Some(NodeTarget::Row(indicator_key)),
        NodeKey::Group(group_key) => Some(NodeTarget::Group(group_key)),
        NodeKey::Menu(_) | NodeKey::Section { .. } | NodeKey::MenuItem(_) => None,
    }
}
