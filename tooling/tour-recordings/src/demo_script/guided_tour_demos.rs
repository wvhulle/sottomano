use sottomano_panel_nodes::group_menus::group_menu_state::GroupMenuTopic;
use sottomano_surfaces::{
    hover_cards::HoverTarget,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::{
        compute_indicators::ComputeIndicatorKey, memory_indicators::MemoryIndicatorKey,
    },
    menu_handles::node_key::NodeKey,
};
use sottomano_widget_scenes::{
    scenes::menu_tour_scenes,
    script_steps::{Step, sole_indicator_key},
};

use crate::demo_script::Demo;

pub(super) const TOUR_HARDWARE: Demo = Demo {
    name: "tour_hardware",
    scene: &menu_tour_scenes::HARDWARE_MENU,
    script: &[
        Step::Press(HoverTarget::Node(NodeKey::Menu(GroupMenuTopic::Hardware))),
        Step::PressText("Compute"),
        Step::HoverRow(|| {
            sole_indicator_key(IndicatorGroupFamily::Compute, ComputeIndicatorKey::CpuLoad)
        }),
        Step::HoverRow(|| {
            sole_indicator_key(
                IndicatorGroupFamily::Compute,
                ComputeIndicatorKey::CpuTemperature,
            )
        }),
        Step::PressText("Memory"),
        Step::HoverRow(|| {
            sole_indicator_key(
                IndicatorGroupFamily::MemoryBoard,
                MemoryIndicatorKey::MemoryUsage,
            )
        }),
    ],
};
