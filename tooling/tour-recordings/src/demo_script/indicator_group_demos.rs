use std::time::Duration;

use sottomano_panel_nodes::group_menus::group_menu_state::GroupMenuTopic;
use sottomano_shell_themes::shell_themes::ShellTheme;
use sottomano_surfaces::{
    hover_cards::HoverTarget, indicator_group_key::IndicatorGroupFamily,
    menu_handles::node_key::NodeKey,
};
use sottomano_widget_scenes::{
    scenes::indicator_group_scenes,
    script_steps::{Step, sole_indicator_key},
};

use crate::demo_script::Demo;

pub(super) const APPEARANCE_LOOKS: Demo = Demo {
    name: "appearance_looks",
    scene: &indicator_group_scenes::APPEARANCE_LOOKS,
    script: &[
        Step::Press(HoverTarget::Node(NodeKey::Menu(GroupMenuTopic::Settings))),
        Step::PressText("Theme"),
        Step::HoverRow(|| sole_indicator_key(IndicatorGroupFamily::Theme, ShellTheme::Frosted)),
        Step::PressText("Frosted"),
        Step::HoverRow(|| sole_indicator_key(IndicatorGroupFamily::Theme, ShellTheme::Clear)),
        Step::RestFor(Duration::from_millis(600)),
    ],
};
