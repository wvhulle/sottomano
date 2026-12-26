use std::borrow::Cow;

use sottomano_surfaces::{
    hover_cards::{HoverTarget, IndicatorKey},
    menu_handles::node_key::NodeKey,
};

#[must_use]
pub fn hovered_card_key(target: &HoverTarget) -> Option<IndicatorKey> {
    match target.node_key()? {
        NodeKey::Row(indicator) => Some(indicator),
        NodeKey::Group(group_key) => Some(IndicatorKey {
            name: Cow::Borrowed(group_key.family.title()),
            group: group_key,
        }),
        NodeKey::Menu(_) | NodeKey::Section { .. } | NodeKey::MenuItem(_) => None,
    }
}
