use sottomano_surfaces::{
    hover_cards::HoverTarget,
    indicator_keys::{
        compute_indicators::ComputeIndicatorKey, memory_indicators::MemoryIndicatorKey,
    },
    menu_handles::{
        menu_paths::{MenuPath, TopMenuPath},
        node_key::NodeKey,
        zone_menu_keys::TopStartMenuKey,
    },
    node_paths::{IndicatorPath, hardware_paths::HardwareIndicatorPath},
};
use sottomano_widget_scenes::{scenes::menu_tour_scenes, script_steps::Step};

use crate::demo_script::{Demo, StillMoment};

pub(super) const TOUR_HARDWARE: Demo = Demo {
    name: "tour_hardware",
    scene: &menu_tour_scenes::HARDWARE_MENU,
    script: &[
        Step::Press(HoverTarget::Node(NodeKey::Menu(MenuPath::Top(
            TopMenuPath::Start(TopStartMenuKey::Hardware),
        )))),
        Step::PressText("Compute"),
        Step::HoverRow(|| {
            IndicatorPath::from(HardwareIndicatorPath::Compute(ComputeIndicatorKey::CpuLoad))
        }),
        Step::HoverRow(|| {
            IndicatorPath::from(HardwareIndicatorPath::Compute(
                ComputeIndicatorKey::CpuTemperature,
            ))
        }),
        Step::PressText("Memory"),
        Step::HoverRow(|| {
            IndicatorPath::from(HardwareIndicatorPath::MemoryBoard(
                MemoryIndicatorKey::MemoryUsage,
            ))
        }),
    ],
    still_moment: StillMoment::EndState,
};
