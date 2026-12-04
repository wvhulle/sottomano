use super::*;
use crate::login_session_presence::{
    focus_time_ledger::{
        ScreenEdge,
        test_steps::{
            at, config, focused, folded, idle_edge, no_window_focused, screen_power_edge,
            sleep_edge, step, whole_day,
        },
    },
    logind_manager::SleepEdge,
    wayland_idle_notify::IdleEdge,
};

#[test]
fn a_short_pause_is_not_spent_but_only_a_long_one_is_a_break() {
    let config = config();
    let paused = folded([
        step(focused("kitty", None), 0),
        step(idle_edge(IdleEdge::Idled), 10),
        step(idle_edge(IdleEdge::Resumed), 11),
    ]);
    let paused = paused.accounted(&config);
    assert_eq!(
        paused.screen_spent(whole_day(), at(20)),
        TimeDelta::minutes(19)
    );
    assert_eq!(paused.screen_run(at(20)), Some(ScreenRun { since: at(0) }));

    let rested = folded([
        step(focused("kitty", None), 0),
        step(idle_edge(IdleEdge::Idled), 20),
        step(idle_edge(IdleEdge::Resumed), 30),
    ]);
    let rested = rested.accounted(&config);
    assert_eq!(
        rested.screen_spent(whole_day(), at(40)),
        TimeDelta::minutes(30)
    );
    assert_eq!(
        rested.last_break(at(40)),
        Some(Interval {
            from: at(20),
            until: at(30)
        })
    );
    assert_eq!(rested.screen_run(at(40)), Some(ScreenRun { since: at(30) }));
    assert_eq!(rested.runs(at(40))[0].since, at(30));
}

#[test]
fn a_lock_screen_taking_focus_during_suspend_does_not_end_the_sleep() {
    let config = config();
    let ledger = folded([
        step(focused("kitty", None), 0),
        step(screen_power_edge(ScreenEdge::Off), 10),
        step(sleep_edge(SleepEdge::Suspending), 50),
        step(no_window_focused(), 50),
        step(screen_power_edge(ScreenEdge::On), 51),
        step(sleep_edge(SleepEdge::Resumed), 800),
    ]);
    let accounted = ledger.accounted(&config);
    assert_eq!(accounted.screen_run(at(400)), None);
    assert_eq!(
        accounted.screen_run(at(801)),
        Some(ScreenRun { since: at(800) })
    );
}

#[test]
fn the_longest_session_spans_short_pauses_and_ends_at_a_break() {
    let config = config();
    let ledger = folded([
        step(focused("kitty", None), 0),
        step(idle_edge(IdleEdge::Idled), 10),
        step(idle_edge(IdleEdge::Resumed), 11),
        step(idle_edge(IdleEdge::Idled), 25),
        step(idle_edge(IdleEdge::Resumed), 35),
    ]);
    assert_eq!(
        ledger
            .accounted(&config)
            .longest_session_within(whole_day(), at(40)),
        Some(Interval {
            from: at(0),
            until: at(25)
        })
    );
}
