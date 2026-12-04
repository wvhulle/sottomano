use chrono::{DateTime, Days, Local, NaiveDate, NaiveTime, TimeDelta, TimeZone};
pub use sottomano_surfaces::notification_toasts::toast_preferences::QuietPhase;

use crate::group_indicators::toggle_control::SwitchPosition;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuietScheduleAdherence {
    Followed,
    Ignored,
}

impl QuietScheduleAdherence {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            QuietScheduleAdherence::Followed => QuietScheduleAdherence::Ignored,
            QuietScheduleAdherence::Ignored => QuietScheduleAdherence::Followed,
        }
    }
}

impl From<QuietScheduleAdherence> for SwitchPosition {
    fn from(schedule_adherence: QuietScheduleAdherence) -> Self {
        match schedule_adherence {
            QuietScheduleAdherence::Followed => SwitchPosition::On,
            QuietScheduleAdherence::Ignored => SwitchPosition::Off,
        }
    }
}

impl From<QuietPhase> for SwitchPosition {
    fn from(quiet_phase: QuietPhase) -> Self {
        match quiet_phase {
            QuietPhase::Active => SwitchPosition::On,
            QuietPhase::Inactive => SwitchPosition::Off,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuietWindow {
    pub start: NaiveTime,
    pub end: NaiveTime,
}

impl QuietWindow {
    #[must_use]
    pub fn contains(&self, clock: NaiveTime) -> bool {
        if self.start <= self.end {
            self.start <= clock && clock < self.end
        } else {
            clock >= self.start || clock < self.end
        }
    }

    #[must_use]
    pub fn phase_at(&self, now: DateTime<Local>) -> QuietPhase {
        if self.contains(now.time()) {
            QuietPhase::Active
        } else {
            QuietPhase::Inactive
        }
    }

    #[must_use]
    pub fn next_transition_into(&self, phase: QuietPhase, now: DateTime<Local>) -> DateTime<Local> {
        let edge = match phase {
            QuietPhase::Active => self.start,
            QuietPhase::Inactive => self.end,
        };
        let today = now.date_naive();
        let date = if edge > now.time() {
            today
        } else {
            today.checked_add_days(Days::new(1)).unwrap_or(today)
        };
        local_at(date, edge, now)
    }

    #[must_use]
    pub fn next_edge(&self, now: DateTime<Local>) -> DateTime<Local> {
        self.next_transition_into(self.phase_at(now).opposite(), now)
    }
}

fn local_at(date: NaiveDate, time: NaiveTime, fallback: DateTime<Local>) -> DateTime<Local> {
    let naive = date.and_time(time);
    Local
        .from_local_datetime(&naive)
        .earliest()
        .or_else(|| {
            Local
                .from_local_datetime(&(naive + TimeDelta::hours(1)))
                .earliest()
        })
        .unwrap_or(fallback)
}
