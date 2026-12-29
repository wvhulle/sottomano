use chrono::{Local, TimeDelta, TimeZone};
use sottomano_bus_contract::notification_quiet_mode::{QuietControlSource, QuietState};
use sottomano_system_readings::desktop_notifications::quiet_requests::{
    QuietRequest, QuietRequestEnd, QuietStatusEnd,
};

use super::{quiet_schedule_control::QuietScheduleControl, quiet_window::QuietPhase};

fn noon() -> chrono::DateTime<Local> {
    Local.with_ymd_and_hms(2026, 12, 11, 12, 0, 0).unwrap()
}

#[test]
fn quiet_lasts_until_the_last_holder_leaves() {
    let mut quiet_group = QuietScheduleControl::default();
    let now = noon();
    quiet_group.follow_request(
        QuietRequest::Hold {
            holder: ":1.10".to_owned(),
        },
        now,
    );
    quiet_group.follow_request(
        QuietRequest::Hold {
            holder: ":1.11".to_owned(),
        },
        now,
    );
    assert_eq!(quiet_group.manual_at(now), Some(QuietPhase::Active));
    let held_status = quiet_group.quiet_status(now);
    assert_eq!(held_status.control, QuietControlSource::Held);
    assert!(matches!(held_status.end, QuietStatusEnd::Unbounded));

    quiet_group.follow_request(QuietRequest::HolderLeft(":1.10".to_owned()), now);
    assert_eq!(quiet_group.manual_at(now), Some(QuietPhase::Active));

    quiet_group.follow_request(QuietRequest::HolderLeft(":1.11".to_owned()), now);
    assert_eq!(quiet_group.manual_at(now), None);
    assert_eq!(
        quiet_group.quiet_status(now).control,
        QuietControlSource::Schedule
    );
}

#[test]
fn quiet_until_a_time_ends_at_that_time() {
    let mut quiet_group = QuietScheduleControl::default();
    let now = noon();
    let until = now + TimeDelta::minutes(25);
    quiet_group.follow_request(
        QuietRequest::Set {
            state: QuietState::Quiet,
            end: QuietRequestEnd::At(until),
        },
        now,
    );
    let status = quiet_group.quiet_status(now);
    assert_eq!(status.state, QuietState::Quiet);
    assert_eq!(status.control, QuietControlSource::Manual);
    assert!(matches!(status.end, QuietStatusEnd::At(end) if end <= until));
    assert_eq!(quiet_group.manual_at(until + TimeDelta::minutes(1)), None);
}

#[test]
fn an_explicit_setting_replaces_the_holds() {
    let mut quiet_group = QuietScheduleControl::default();
    let now = noon();
    quiet_group.follow_request(
        QuietRequest::Hold {
            holder: ":1.10".to_owned(),
        },
        now,
    );
    quiet_group.follow_request(
        QuietRequest::Set {
            state: QuietState::Audible,
            end: QuietRequestEnd::At(now + TimeDelta::hours(1)),
        },
        now,
    );
    quiet_group.follow_request(QuietRequest::HolderLeft(":1.10".to_owned()), now);
    assert_eq!(quiet_group.manual_at(now), Some(QuietPhase::Inactive));
}
