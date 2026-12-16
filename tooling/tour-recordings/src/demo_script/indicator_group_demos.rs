use std::time::Duration;

use sottomano_panel_nodes::group_menus::group_menu_state::GroupMenuTopic;
use sottomano_surfaces::{
    hover_cards::HoverTarget, indicator_group_identity::IndicatorGroupFamily,
    menu_handles::node_key::NodeKey,
};
use sottomano_widget_scenes::{
    scenes::indicator_group_scenes,
    script_steps::{Step, indicator_row},
};

use crate::demo_script::Demo;

pub(super) const APP_LAUNCHER_FREQUENT: Demo = Demo {
    name: "app_launcher_frequent",
    scene: &indicator_group_scenes::APP_LAUNCHER_FREQUENT,
    script: &[
        Step::Press(HoverTarget::Node(NodeKey::Menu(
            GroupMenuTopic::Applications,
        ))),
        Step::PressText("Frequently launched on this workspace"),
        Step::HoverText("Firefox"),
    ],
};

pub(super) const APPEARANCE_LOOKS: Demo = Demo {
    name: "appearance_looks",
    scene: &indicator_group_scenes::APPEARANCE_LOOKS,
    script: &[
        Step::Press(HoverTarget::Node(NodeKey::Menu(GroupMenuTopic::Settings))),
        Step::PressText("Appearance presets"),
        Step::Hover(indicator_row(
            IndicatorGroupFamily::AppearancePresets,
            "Frosted dark",
        )),
        Step::PressText("Frosted dark"),
        Step::Hover(indicator_row(
            IndicatorGroupFamily::AppearancePresets,
            "Clear dark",
        )),
        Step::RestFor(Duration::from_millis(600)),
    ],
};
