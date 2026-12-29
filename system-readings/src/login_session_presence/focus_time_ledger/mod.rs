mod away_reasons;
mod focus_identity;
mod focus_units;
mod presence_accounting;
mod presence_timeline;
mod recorded_spans;
mod switch_heat_gradient;
#[cfg(test)]
mod test_steps;
mod time_intervals;
mod unit_accounting;
mod window_focus_timeline;

use std::{mem::take, path::Path};

use chrono::{DateTime, Utc};
use sottomano_compositor_model::compositor_ids::WindowId;
use sottomano_toml_config::panel_menus::agenda_menu::focus_session::FocusSessionConfig;

use self::{away_reasons::LatestAwayReasons, window_focus_timeline::OngoingWindowFocus};
pub use self::{
    away_reasons::ScreenEdge,
    focus_identity::{FocusIdentity, FocusProject, Focused, ProjectProbeTarget},
    focus_units::{DailyBudget, FocusUnit, Presence},
    presence_accounting::{BreakCause, FocusRun, ScreenRun, TakenBreak},
    recorded_spans::{FocusSpan, LoadedSpans, PresenceSpan, SpanWrite},
    time_intervals::{Interval, LAST_DAY, LAST_HOUR, TrailingPeriod},
    unit_accounting::{BudgetStanding, BudgetStatus, UnitTotal},
};
use crate::login_session_presence::{logind_manager::SleepEdge, wayland_idle_notify::IdleEdge};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum FocusSignal {
    WindowFocused(Focused),
    #[default]
    NoWindowFocused,
    Idle(IdleEdge),
    Sleep(SleepEdge),
    ScreenPower(ScreenEdge),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusLedger {
    tracking_started_at: DateTime<Utc>,
    finished_window_focus_spans: Vec<FocusSpan>,
    ongoing_window_focus: OngoingWindowFocus,
    finished_presence_spans: Vec<PresenceSpan>,
    ongoing_presence_span: PresenceSpan,
    latest_away_reasons: LatestAwayReasons,
}

#[derive(Debug, Clone, Copy)]
pub struct Accounting<'ledger> {
    pub ledger: &'ledger FocusLedger,
    pub config: &'ledger FocusSessionConfig,
}

impl FocusLedger {
    #[must_use]
    pub fn started_at(now: DateTime<Utc>) -> Self {
        Self {
            tracking_started_at: now,
            finished_window_focus_spans: Vec::new(),
            ongoing_window_focus: OngoingWindowFocus::NoWindowFocused,
            finished_presence_spans: Vec::new(),
            ongoing_presence_span: PresenceSpan {
                state: Presence::Active,
                started_at: now,
                ended_at: now,
            },
            latest_away_reasons: LatestAwayReasons::default(),
        }
    }

    pub fn load_history(&mut self, loaded: LoadedSpans, config: &FocusSessionConfig) {
        let tracking_started_at = self.tracking_started_at;
        let shortest_counted_focus = config.shortest_counted_focus;
        let tracked_spans = take(&mut self.finished_window_focus_spans);
        for span in loaded
            .window_focus_spans
            .into_iter()
            .filter(|span| span.started_at < tracking_started_at)
            .chain(tracked_spans)
        {
            self.keep_finished_window_focus(span, shortest_counted_focus);
        }
        self.finished_presence_spans = loaded
            .presence_spans
            .into_iter()
            .filter(|span| span.started_at < tracking_started_at)
            .chain(self.finished_presence_spans.drain(..))
            .collect();
    }

    #[must_use]
    pub fn accounted<'ledger>(
        &'ledger self,
        config: &'ledger FocusSessionConfig,
    ) -> Accounting<'ledger> {
        Accounting {
            ledger: self,
            config,
        }
    }

    pub fn fold(
        &mut self,
        signal: FocusSignal,
        now: DateTime<Utc>,
        config: &FocusSessionConfig,
    ) -> Vec<SpanWrite> {
        let shortest_counted_focus = config.shortest_counted_focus;
        self.ongoing_presence_span.ended_at = now;
        let mut span_writes: Vec<SpanWrite> = self
            .ongoing_focus_write(now, shortest_counted_focus)
            .into_iter()
            .chain([SpanWrite::RecordPresenceSpan(
                self.ongoing_presence_span.clone(),
            )])
            .collect();
        match signal {
            FocusSignal::WindowFocused(focused) => {
                self.focus_window(&focused, now, shortest_counted_focus);
            }
            FocusSignal::NoWindowFocused => self.lose_window_focus(shortest_counted_focus),
            away_signal => span_writes.extend(self.follow_away_reason(&away_signal, now)),
        }
        span_writes
    }

    pub fn forget_ended_before(&mut self, cutoff: DateTime<Utc>) {
        self.finished_window_focus_spans
            .retain(|span| span.ended_at >= cutoff);
        self.finished_presence_spans
            .retain(|span| span.ended_at >= cutoff);
    }

    #[must_use]
    pub fn project_shown_in(&self, window: WindowId) -> Option<&Path> {
        self.focused_window_span()
            .filter(|span| span.window == window)?
            .units
            .iter()
            .find_map(|unit| match unit {
                FocusUnit::Project(root) => Some(root.as_path()),
                FocusUnit::App(_) | FocusUnit::Site(_) => None,
            })
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;

    use super::{
        test_steps::{
            BROWSER_WINDOW, TERMINAL_WINDOW, at, config, focused_in, no_window_focused, visiting,
            whole_day,
        },
        *,
    };

    fn recorded_window_focus_spans(span_writes: &[SpanWrite]) -> Vec<&FocusSpan> {
        span_writes
            .iter()
            .filter_map(|write| match write {
                SpanWrite::RecordWindowFocusSpan(span) => Some(span),
                SpanWrite::RecordPresenceSpan(_) => None,
            })
            .collect()
    }

    #[test]
    fn a_focus_flicker_is_neither_kept_nor_recorded_nor_splits_the_stay() {
        let config = config();
        let flicker_started_at = at(10);
        let flicker_ended_at = flicker_started_at + TimeDelta::milliseconds(400);
        let mut ledger = FocusLedger::started_at(at(0));
        ledger.fold(focused_in(TERMINAL_WINDOW, "kitty"), at(0), &config);
        ledger.fold(
            focused_in(BROWSER_WINDOW, "firefox"),
            flicker_started_at,
            &config,
        );
        let span_writes = ledger.fold(
            focused_in(TERMINAL_WINDOW, "kitty"),
            flicker_ended_at,
            &config,
        );
        assert!(recorded_window_focus_spans(&span_writes).is_empty());
        assert!(ledger.finished_window_focus_spans.is_empty());
        assert_eq!(ledger.focused_window_span().unwrap().started_at, at(0));
        assert_eq!(
            ledger
                .accounted(&config)
                .switches_within(whole_day(), at(20)),
            1
        );
    }

    #[test]
    fn navigating_to_another_site_starts_a_span_counted_under_that_site() {
        let config = config();
        let mut ledger = FocusLedger::started_at(at(0));
        ledger.fold(visiting(BROWSER_WINDOW, "docs.example.org"), at(0), &config);
        ledger.fold(visiting(BROWSER_WINDOW, "docs.example.org"), at(5), &config);
        assert!(ledger.finished_window_focus_spans.is_empty());
        ledger.fold(
            visiting(BROWSER_WINDOW, "news.example.com"),
            at(10),
            &config,
        );
        assert_eq!(
            ledger
                .finished_window_focus_spans
                .iter()
                .map(|span| span.units.clone())
                .collect::<Vec<_>>(),
            [vec![
                FocusUnit::App("firefox".to_owned()),
                FocusUnit::Site("docs.example.org".to_owned()),
            ]]
        );
        assert_eq!(
            ledger.focused_window_span().unwrap().units,
            [
                FocusUnit::App("firefox".to_owned()),
                FocusUnit::Site("news.example.com".to_owned()),
            ]
        );
    }

    #[test]
    fn a_site_is_budgeted_among_the_projects() {
        let config = FocusSessionConfig {
            project_daily_budget_minutes: [("news.example.com".to_owned(), 20)].into(),
            ..config()
        };
        assert_eq!(
            FocusUnit::Site("news.example.com".to_owned()).budget(&config),
            DailyBudget::Limited(TimeDelta::minutes(20))
        );
        assert_eq!(
            FocusUnit::Site("docs.example.org".to_owned()).budget(&config),
            DailyBudget::Unlimited
        );
    }

    #[test]
    fn forgetting_keeps_only_spans_that_end_after_the_cutoff() {
        let config = config();
        let mut ledger = FocusLedger::started_at(at(0));
        ledger.fold(focused_in(TERMINAL_WINDOW, "kitty"), at(0), &config);
        ledger.fold(focused_in(BROWSER_WINDOW, "firefox"), at(10), &config);
        ledger.fold(focused_in(TERMINAL_WINDOW, "kitty"), at(20), &config);
        ledger.fold(no_window_focused(), at(30), &config);
        ledger.forget_ended_before(at(15));
        assert_eq!(
            ledger
                .finished_window_focus_spans
                .iter()
                .map(|span| span.window)
                .collect::<Vec<_>>(),
            [2, 1].map(WindowId::from)
        );
    }
}
