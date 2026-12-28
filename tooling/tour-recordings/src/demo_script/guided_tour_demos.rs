use sottomano_panel_nodes::group_menus::group_menu_state::GroupMenuTopic;
use sottomano_surfaces::{
    hover_cards::HoverTarget,
    indicator_keys::{
        compute_indicators::ComputeIndicatorKey, memory_indicators::MemoryIndicatorKey,
    },
    menu_handles::node_key::NodeKey,
    node_paths::{IndicatorPath, hardware_paths::HardwareIndicatorPath},
};
use sottomano_widget_scenes::{scenes::menu_tour_scenes, script_steps::Step};

use crate::demo_script::Demo;

pub(super) const TOUR_HARDWARE: Demo = Demo {
    name: "tour_hardware",
    scene: &menu_tour_scenes::HARDWARE_MENU,
    script: &[
        Step::Press(HoverTarget::Node(NodeKey::Menu(GroupMenuTopic::Hardware))),
        Step::PressText("Compute"),
        Step::HoverRow(|| {
            IndicatorPath::Hardware(HardwareIndicatorPath::Compute(ComputeIndicatorKey::CpuLoad))
        }),
        Step::HoverRow(|| {
            IndicatorPath::Hardware(HardwareIndicatorPath::Compute(
                ComputeIndicatorKey::CpuTemperature,
            ))
        }),
        Step::PressText("Memory"),
        Step::HoverRow(|| {
            IndicatorPath::Hardware(HardwareIndicatorPath::MemoryBoard(
                MemoryIndicatorKey::MemoryUsage,
            ))
        }),
    ],
};
