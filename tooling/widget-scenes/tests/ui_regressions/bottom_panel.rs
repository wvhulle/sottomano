use sottomano_compositor_model::compositor_ids::WorkspaceId;
use sottomano_surfaces::hover_cards::HoverTarget;
use sottomano_system_readings::screen_brightness_color::solar_switch_schedule::ColorMode;
use sottomano_widget_scenes::{
    scenes::desktop_session_scenes, script_steps::Step, scripted_session::ScriptedSession,
    showcase_program::booting_clock,
};

use crate::snapshot_check::assert_matches_snapshot;

#[test]
#[ignore = "slow screenshot snapshot; run with cargo test -- --ignored"]
fn hovered_workspace_shows_its_card() {
    let mut session = ScriptedSession::start(
        &desktop_session_scenes::BOTTOM_BAR,
        booting_clock(),
        ColorMode::Dark,
    );
    session.perform(&Step::Hover(HoverTarget::Workspace(WorkspaceId::known(2))));
    assert_matches_snapshot(&mut session, "bottom_panel/workspace_hovered");
}
