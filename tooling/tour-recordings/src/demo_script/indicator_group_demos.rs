use std::time::Duration;

use sottomano_panel_nodes::group_menus::group_menu_state::GroupMenuTopic;
use sottomano_shell_themes::shell_themes::ShellTheme;
use sottomano_surfaces::{
    hover_cards::HoverTarget,
    menu_handles::node_key::NodeKey,
    node_paths::{IndicatorPath, settings_paths::SettingsIndicatorPath},
};
use sottomano_widget_scenes::{scenes::indicator_group_scenes, script_steps::Step};

use crate::demo_script::Demo;

pub(super) const APPEARANCE_LOOKS: Demo = Demo {
    name: "appearance_looks",
    scene: &indicator_group_scenes::APPEARANCE_LOOKS,
    script: &[
        Step::Press(HoverTarget::Node(NodeKey::Menu(GroupMenuTopic::Settings))),
        Step::PressText("Theme"),
        Step::HoverRow(|| {
            IndicatorPath::Settings(SettingsIndicatorPath::Theme(ShellTheme::Frosted))
        }),
        Step::PressText("Frosted"),
        Step::HoverRow(|| IndicatorPath::Settings(SettingsIndicatorPath::Theme(ShellTheme::Clear))),
        Step::RestFor(Duration::from_millis(600)),
    ],
};
