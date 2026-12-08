use std::time::Duration;

use sottomano_panel_nodes::group_menus::group_menu_state::{
    GroupMenuPin, GroupMenuTopic, PanelPin, PanelPinDuration,
};
use sottomano_surfaces::{
    hover_cards::HoverTarget,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
    menu_handles::node_key::NodeKey,
};
use sottomano_widget_scenes::{
    scenes::{group_menu_scenes, menu_tour_scenes},
    script_steps::{Step, sole_indicator_key},
};

use crate::demo_script::Demo;

pub(super) const GROUP_MENU_ACCORDION_SEVERAL: Demo = Demo {
    name: "group_menu_accordion_several",
    scene: &group_menu_scenes::GROUP_MENU_ACCORDION_SEVERAL,
    script: &[
        Step::Press(HoverTarget::Node(NodeKey::Menu(GroupMenuTopic::Hardware))),
        Step::PressText("Compute"),
        Step::PressText("Memory"),
    ],
};

const PINNED_CPU_TEMPERATURE: GroupMenuPin = GroupMenuPin::Item(sole_indicator_key(
    IndicatorGroupFamily::Compute,
    "CPU temperature",
));

const PINNED_CPU_TEMPERATURE_ON_PANEL: PanelPin = PanelPin {
    menu: GroupMenuTopic::Hardware,
    entry: PINNED_CPU_TEMPERATURE,
    duration: PanelPinDuration::Permanent,
};

pub(super) const GROUP_MENU_PIN: Demo = Demo {
    name: "group_menu_pin",
    scene: &menu_tour_scenes::HARDWARE_MENU,
    script: &[
        Step::Press(HoverTarget::Node(NodeKey::Menu(GroupMenuTopic::Hardware))),
        Step::HoverText("Compute"),
        Step::PressPin(PINNED_CPU_TEMPERATURE),
        Step::PressAway,
        Step::HoverPinned(PINNED_CPU_TEMPERATURE_ON_PANEL),
    ],
};

pub(super) const GROUP_MENU_SETTINGS: Demo = Demo {
    name: "group_menu_settings",
    scene: &group_menu_scenes::GROUP_MENU_SETTINGS,
    script: &[
        Step::Press(HoverTarget::Node(NodeKey::Menu(GroupMenuTopic::Settings))),
        Step::PressText("Panel bars"),
        Step::RestFor(Duration::from_millis(600)),
    ],
};

pub(super) const COMPUTE_CPU_PINNED: Demo = Demo {
    name: "compute_cpu_pinned",
    scene: &group_menu_scenes::COMPUTE_CPU_PINNED,
    script: &[
        Step::HoverFace(IndicatorGroupIdentity::sole(IndicatorGroupFamily::Compute)),
        Step::PressFace(IndicatorGroupIdentity::sole(IndicatorGroupFamily::Compute)),
    ],
};
