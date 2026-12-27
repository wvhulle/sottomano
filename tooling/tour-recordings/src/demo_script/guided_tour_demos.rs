use sottomano_panel_nodes::group_menus::group_menu_state::GroupMenuTopic;
use sottomano_surfaces::{
    hover_cards::HoverTarget, indicator_group_key::IndicatorGroupFamily,
    menu_handles::node_key::NodeKey,
};
use sottomano_widget_scenes::{
    scenes::menu_tour_scenes,
    script_steps::{Step, indicator_row},
};

use crate::demo_script::Demo;

pub(super) const TOUR_HARDWARE: Demo = Demo {
    name: "tour_hardware",
    scene: &menu_tour_scenes::HARDWARE_MENU,
    script: &[
        Step::Press(HoverTarget::Node(NodeKey::Menu(GroupMenuTopic::Hardware))),
        Step::PressText("Compute"),
        Step::Hover(indicator_row(IndicatorGroupFamily::Compute, "CPU load")),
        Step::Hover(indicator_row(
            IndicatorGroupFamily::Compute,
            "CPU temperature",
        )),
        Step::PressText("Memory"),
        Step::Hover(indicator_row(IndicatorGroupFamily::MemoryBoard, "RAM")),
    ],
};
