use super::synced_value::{SourceLag, SyncedValue, WriteOutcome};

const PERCENT_STEP: f32 = 1.0;

fn lamp_at(reported_value: f32) -> SyncedValue {
    let mut lamp_level = SyncedValue::default();
    lamp_level.source_reported(reported_value, PERCENT_STEP);
    lamp_level
}

fn assert_follows(lamp_level: &SyncedValue, expected_value: f32) {
    assert_eq!(lamp_level.shown_value().to_bits(), expected_value.to_bits());
    assert_eq!(lamp_level.source_lag(PERCENT_STEP), SourceLag::CaughtUp);
}

#[test]
fn lamp_turned_off_after_reporting_before_the_write_finished() {
    let mut lamp_level = lamp_at(30.0);
    assert_eq!(lamp_level.scrolled_to(60.0), Some(60.0));
    lamp_level.source_reported(60.0, PERCENT_STEP);
    assert_eq!(
        lamp_level.level_write_finished(60.0, WriteOutcome::Accepted),
        None
    );
    lamp_level.source_reported(0.0, PERCENT_STEP);
    assert_follows(&lamp_level, 0.0);
}

#[test]
fn fading_lamp_keeps_its_ghost_until_arrival() {
    let mut lamp_level = lamp_at(30.0);
    assert_eq!(lamp_level.scrolled_to(60.0), Some(60.0));
    assert_eq!(
        lamp_level.level_write_finished(60.0, WriteOutcome::Accepted),
        None
    );
    lamp_level.source_reported(45.0, PERCENT_STEP);
    assert_eq!(
        lamp_level.source_lag(PERCENT_STEP),
        SourceLag::LaggingAt(45.0)
    );
    lamp_level.source_reported(60.0, PERCENT_STEP);
    assert_follows(&lamp_level, 60.0);
}

#[test]
fn lamp_settled_off_target_is_followed_when_turned_off() {
    let mut lamp_level = lamp_at(30.0);
    assert_eq!(lamp_level.scrolled_to(60.0), Some(60.0));
    assert_eq!(
        lamp_level.level_write_finished(60.0, WriteOutcome::Accepted),
        None
    );
    lamp_level.source_reported(62.0, PERCENT_STEP);
    lamp_level.source_reported(0.0, PERCENT_STEP);
    assert_follows(&lamp_level, 0.0);
}

#[test]
fn rejected_write_is_not_retried() {
    let mut lamp_level = lamp_at(30.0);
    assert_eq!(lamp_level.scrolled_to(60.0), Some(60.0));
    assert_eq!(
        lamp_level.level_write_finished(60.0, WriteOutcome::Rejected),
        None
    );
    assert_follows(&lamp_level, 30.0);
}

#[test]
fn abandoned_level_can_be_requested_again() {
    let mut lamp_level = lamp_at(30.0);
    assert_eq!(lamp_level.scrolled_to(60.0), Some(60.0));
    lamp_level.abandon_request();
    lamp_level.source_reported(0.0, PERCENT_STEP);
    assert_eq!(
        lamp_level.level_write_finished(60.0, WriteOutcome::Accepted),
        None
    );
    assert_eq!(lamp_level.scrolled_to(60.0), Some(60.0));
}

#[test]
fn newer_request_is_written_once_the_first_write_finishes() {
    let mut lamp_level = lamp_at(30.0);
    assert_eq!(lamp_level.scrolled_to(40.0), Some(40.0));
    assert_eq!(lamp_level.scrolled_to(60.0), None);
    assert_eq!(
        lamp_level.level_write_finished(40.0, WriteOutcome::Accepted),
        Some(60.0)
    );
}
