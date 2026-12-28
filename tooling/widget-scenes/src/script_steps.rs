use std::time::Duration;

use sottomano_panel_nodes::group_menus::group_menu_state::{GroupMenuPin, PanelPin};
use sottomano_surfaces::{
    hover_cards::{HoverTarget, IndicatorKey},
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey},
    indicator_keys::erased_child_key::{ChildIdentity, ErasedChildKey},
};

pub enum Step {
    Hover(HoverTarget),
    HoverRow(fn() -> IndicatorKey),
    Press(HoverTarget),
    HoverFace(IndicatorGroupKey),
    PressFace(IndicatorGroupKey),
    PressPin(GroupMenuPin),
    HoverPinned(PanelPin),
    ReleasePinned(PanelPin),
    PressAway,
    DragFace { group: IndicatorGroupKey, by: f32 },
    HoverText(&'static str),
    PressText(&'static str),
    RestFor(Duration),
}

#[must_use]
pub fn sole_indicator_key(
    family: IndicatorGroupFamily,
    child_key: impl ChildIdentity,
) -> IndicatorKey {
    IndicatorKey {
        group: IndicatorGroupKey::sole(family),
        child: ErasedChildKey::erasing(child_key),
    }
}
