use std::time::Duration;

use sottomano_panel_nodes::group_menus::group_menu_state::GroupMenuTopic;
use sottomano_surfaces::{
    hover_cards::HoverTarget, indicator_group_key::IndicatorGroupFamily,
    menu_handles::node_key::NodeKey,
};
use sottomano_widget_scenes::{
    scenes::indicator_group_scenes,
    script_steps::{Step, indicator_row},
};

use crate::demo_script::Demo;

pub(super) const APPEARANCE_LOOKS: Demo = Demo {
    name: "appearance_looks",
    scene: &indicator_group_scenes::APPEARANCE_LOOKS,
    script: &[
        Step::Press(HoverTarget::Node(NodeKey::Menu(GroupMenuTopic::Settings))),
        Step::PressText("Theme"),
        Step::Hover(indicator_row(IndicatorGroupFamily::Theme, "Frosted")),
        Step::PressText("Frosted"),
        Step::Hover(indicator_row(IndicatorGroupFamily::Theme, "Clear")),
        Step::RestFor(Duration::from_millis(600)),
    ],
};
