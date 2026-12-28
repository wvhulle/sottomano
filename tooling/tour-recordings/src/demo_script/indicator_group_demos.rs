use std::time::Duration;

use sottomano_shell_themes::shell_themes::ShellTheme;
use sottomano_surfaces::{
    hover_cards::HoverTarget,
    menu_handles::{
        menu_paths::{BottomMenuPath, MenuPath},
        node_key::NodeKey,
        zone_menu_keys::BottomStartMenuKey,
    },
    node_paths::{IndicatorPath, settings_paths::SettingsIndicatorPath},
};
use sottomano_widget_scenes::{scenes::indicator_group_scenes, script_steps::Step};

use crate::demo_script::{Demo, StillMoment};

pub(super) const APPEARANCE_LOOKS: Demo = Demo {
    name: "appearance_looks",
    scene: &indicator_group_scenes::APPEARANCE_LOOKS,
    script: &[
        Step::Press(HoverTarget::Node(NodeKey::Menu(MenuPath::Bottom(
            BottomMenuPath::Start(BottomStartMenuKey::Settings),
        )))),
        Step::PressText("Theme"),
        Step::HoverRow(|| IndicatorPath::from(SettingsIndicatorPath::Theme(ShellTheme::Frosted))),
        Step::PressText("Frosted"),
        Step::HoverRow(|| IndicatorPath::from(SettingsIndicatorPath::Theme(ShellTheme::Clear))),
        Step::RestFor(Duration::from_millis(600)),
    ],
    still_moment: StillMoment::EndState,
};
