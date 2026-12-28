use std::time::Duration;

use sottomano_panel_nodes::group_menus::group_menu_state::{GroupMenuPin, PanelPin};
use sottomano_surfaces::{
    hover_cards::HoverTarget,
    node_paths::{IndicatorPath, group_paths::GroupPath},
};

pub enum Step {
    Hover(HoverTarget),
    HoverRow(fn() -> IndicatorPath),
    Press(HoverTarget),
    HoverFace(GroupPath),
    PressFace(GroupPath),
    PressPin(GroupMenuPin),
    HoverPinned(PanelPin),
    ReleasePinned(PanelPin),
    PressAway,
    DragFace { group: GroupPath, by: f32 },
    HoverText(&'static str),
    PressText(&'static str),
    RestFor(Duration),
}
