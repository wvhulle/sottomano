use chrono::{DateTime, TimeDelta, Utc};
use sottomano_compositor_model::compositor_ids::WindowId;
use sottomano_toml_config::panel_menus::agenda_menu::focus_session::FocusSessionConfig;

use super::{
    FocusLedger, FocusSignal,
    away_reasons::ScreenEdge,
    focus_identity::{FocusProject, Focused},
    time_intervals::Interval,
};
use crate::login_session_presence::{logind_manager::SleepEdge, wayland_idle_notify::IdleEdge};

pub(super) fn at(minutes: i64) -> DateTime<Utc> {
    "2026-10-14T10:00:00Z".parse::<DateTime<Utc>>().unwrap() + TimeDelta::minutes(minutes)
}

pub(super) fn config() -> FocusSessionConfig {
    FocusSessionConfig {
        idle_after: TimeDelta::minutes(3),
        ..FocusSessionConfig::default()
    }
}

pub(super) const TERMINAL_WINDOW: WindowId = WindowId::known(1);
pub(super) const BROWSER_WINDOW: WindowId = WindowId::known(2);

pub(super) fn focused(app_id: &str) -> FocusSignal {
    focused_in(TERMINAL_WINDOW, app_id)
}

pub(super) fn focused_in(window: WindowId, app_id: &str) -> FocusSignal {
    FocusSignal::WindowFocused(Focused {
        window,
        app_id: app_id.to_owned(),
        project: FocusProject::OutsideRepository,
    })
}

pub(super) fn visiting(window: WindowId, host: &str) -> FocusSignal {
    FocusSignal::WindowFocused(Focused {
        window,
        app_id: "firefox".to_owned(),
        project: FocusProject::Site(host.to_owned()),
    })
}

pub(super) fn no_window_focused() -> FocusSignal {
    FocusSignal::NoWindowFocused
}

pub(super) fn idle_edge(edge: IdleEdge) -> FocusSignal {
    FocusSignal::Idle(edge)
}

pub(super) fn sleep_edge(edge: SleepEdge) -> FocusSignal {
    FocusSignal::Sleep(edge)
}

pub(super) fn screen_power_edge(edge: ScreenEdge) -> FocusSignal {
    FocusSignal::ScreenPower(edge)
}

pub(super) struct Step {
    signal: FocusSignal,
    minute: i64,
}

pub(super) fn step(signal: FocusSignal, minute: i64) -> Step {
    Step { signal, minute }
}

pub(super) fn folded(steps: impl IntoIterator<Item = Step>) -> FocusLedger {
    let mut ledger = FocusLedger::started_at(at(0));
    for step in steps {
        ledger.fold(step.signal, at(step.minute), &config());
    }
    ledger
}

pub(super) fn whole_day() -> Interval {
    Interval {
        from: at(-60),
        until: at(600),
    }
}
