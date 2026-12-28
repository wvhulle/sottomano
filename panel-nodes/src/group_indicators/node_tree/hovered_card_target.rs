use sottomano_surfaces::{hover_cards::HoverTarget, menu_handles::node_key::NodeKey};

use super::NodeTarget;

#[must_use]
pub fn hovered_card_target(target: &HoverTarget) -> Option<NodeTarget> {
    match target.node_key()? {
        NodeKey::Row(indicator_path) => Some(NodeTarget::Row(indicator_path)),
        NodeKey::Group(group_path) => Some(NodeTarget::Group(group_path)),
        NodeKey::Menu(_) | NodeKey::Section { .. } | NodeKey::MenuItem(_) => None,
    }
}
