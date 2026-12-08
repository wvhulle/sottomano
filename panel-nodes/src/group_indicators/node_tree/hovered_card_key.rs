use std::borrow::Cow;

use sottomano_surfaces::{
    hover_cards::{HoverTarget, IndicatorKey},
    menu_handles::node_key::NodeKey,
};

#[must_use]
pub fn hovered_card_key(target: &HoverTarget) -> Option<IndicatorKey> {
    match target.node_key()? {
        NodeKey::Row(indicator) => Some(indicator),
        NodeKey::Group(identity) => Some(IndicatorKey {
            name: Cow::Borrowed(identity.family.title()),
            group: identity,
        }),
        NodeKey::Menu(_)
        | NodeKey::Section { .. }
        | NodeKey::DbusMenuItem(_)
        | NodeKey::LauncherSubmenu(_) => None,
    }
}
