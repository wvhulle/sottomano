use sottomano_system_readings::screen_brightness_color::solar_switch_schedule::ColorMode;
use sottomano_widget_scenes::{
    scenes::{group_menu_scenes, indicator_group_scenes},
    scripted_session::ScriptedSession,
    showcase_program::booting_clock,
};

use crate::snapshot_check::assert_matches_snapshot;

#[test]
#[ignore = "slow screenshot snapshot; run with cargo test -- --ignored"]
fn audio_indicator_rests_on_panel() {
    let mut session = ScriptedSession::start(
        &indicator_group_scenes::AUDIO_VOLUME,
        booting_clock(),
        ColorMode::Dark,
    );
    session.rest();
    assert_matches_snapshot(&mut session, "panel_indicator_rows/audio_resting");
}

#[test]
#[ignore = "slow screenshot snapshot; run with cargo test -- --ignored"]
fn pinned_compute_indicator_rests_on_panel() {
    let mut session = ScriptedSession::start(
        &group_menu_scenes::COMPUTE_CPU_PINNED,
        booting_clock(),
        ColorMode::Dark,
    );
    session.rest();
    assert_matches_snapshot(&mut session, "panel_indicator_rows/compute_pinned_resting");
}
