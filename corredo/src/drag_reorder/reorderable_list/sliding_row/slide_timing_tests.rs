use std::collections::HashMap;

use iced::time::{Duration, Instant};

use super::SlidingRowState;
use crate::transitions::{MotionState, RedrawClock};

const SLIDE_DURATION: Duration = Duration::from_millis(200);
const SLOT_KEY: u8 = 7;

fn row_resting_at(start: f32, last_frame: Instant) -> SlidingRowState<u8> {
    let mut row_state = SlidingRowState {
        keys: vec![SLOT_KEY],
        child_starts: HashMap::new(),
        awaiting_slides: HashMap::new(),
        redraw_clock: RedrawClock::FrameAt(last_frame),
    };
    row_state.sliding_start(SLOT_KEY, start, SLIDE_DURATION);
    row_state
}

fn slot_position_at(row_state: &mut SlidingRowState<u8>, target: f32, frame: Instant) -> f32 {
    row_state.redraw_clock = RedrawClock::FrameAt(frame);
    row_state.sliding_start(SLOT_KEY, target, SLIDE_DURATION)
}

fn assert_slot_at(slot_position: f32, expected_position: f32) {
    assert!(
        (slot_position - expected_position).abs() < f32::EPSILON,
        "slot at {slot_position}, expected {expected_position}"
    );
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "slide timing is measured against a real starting instant"
)]
fn a_reorder_after_an_idle_spell_still_slides_instead_of_jumping() {
    let idle_since = Instant::now();
    let mut row_state = row_resting_at(0.0, idle_since);

    assert_slot_at(slot_position_at(&mut row_state, 100.0, idle_since), 0.0);

    let next_frame = idle_since + Duration::from_secs(5);
    assert_eq!(
        row_state.launch_awaiting_slides(next_frame),
        MotionState::Moving
    );
    let halfway = slot_position_at(&mut row_state, 100.0, next_frame + SLIDE_DURATION / 2);
    assert!(halfway > 0.0 && halfway < 100.0, "halfway at {halfway}");
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "slide timing is measured against a real starting instant"
)]
fn a_second_reorder_slides_from_where_the_first_one_ended() {
    let idle_since = Instant::now();
    let mut row_state = row_resting_at(0.0, idle_since);
    slot_position_at(&mut row_state, 100.0, idle_since);
    let first_launch = idle_since + Duration::from_secs(1);
    row_state.launch_awaiting_slides(first_launch);
    let first_settled = first_launch + SLIDE_DURATION * 2;
    assert_slot_at(
        slot_position_at(&mut row_state, 100.0, first_settled),
        100.0,
    );
    assert_eq!(
        row_state.launch_awaiting_slides(first_settled),
        MotionState::Settled
    );

    assert_slot_at(
        slot_position_at(&mut row_state, 200.0, first_settled),
        100.0,
    );
    let second_launch = first_settled + Duration::from_secs(5);
    row_state.launch_awaiting_slides(second_launch);
    let halfway = slot_position_at(&mut row_state, 200.0, second_launch + SLIDE_DURATION / 2);
    assert!(halfway > 100.0 && halfway < 200.0, "halfway at {halfway}");
}
