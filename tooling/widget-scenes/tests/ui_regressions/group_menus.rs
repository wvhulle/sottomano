use sottomano_surfaces::{
    hover_cards::HoverTarget,
    menu_handles::{
        menu_paths::{MenuPath, TopMenuPath},
        node_key::NodeKey,
        zone_menu_keys::TopStartMenuKey,
    },
};
use sottomano_system_readings::screen_brightness_color::solar_switch_schedule::ColorMode;
use sottomano_widget_scenes::{
    scenes::group_menu_scenes, script_steps::Step, scripted_session::ScriptedSession,
    showcase_program::booting_clock,
};

use crate::snapshot_check::assert_matches_snapshot;

#[test]
#[ignore = "slow screenshot snapshot; run with cargo test -- --ignored"]
fn hardware_menu_opens_compute_group() {
    let mut session = ScriptedSession::start(
        &group_menu_scenes::GROUP_MENU_ACCORDION_SEVERAL,
        booting_clock(),
        ColorMode::Dark,
    );
    session.perform(&Step::Press(HoverTarget::Node(NodeKey::Menu(
        MenuPath::Top(TopMenuPath::Start(TopStartMenuKey::Hardware)),
    ))));
    assert_matches_snapshot(&mut session, "group_menus/hardware_open");
    session.perform(&Step::PressText("Compute"));
    assert_matches_snapshot(&mut session, "group_menus/hardware_compute_expanded");
}
