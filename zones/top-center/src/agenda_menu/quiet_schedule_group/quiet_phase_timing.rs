use std::{collections::BTreeSet, time::Duration};

use chrono::{DateTime, Local, TimeDelta};
use iced::{Task, task};
use sottomano_panel_proxy::notification_quiet_mode::{QuietControlSource, QuietState};
use sottomano_system_readings::desktop_notifications::quiet_requests::{
    QuietRequest, QuietRequestEnd, QuietStatus, QuietStatusEnd,
};
use tokio::time::sleep;

use super::{
    QuietScheduleGroup, QuietScheduleMessage,
    quiet_window::{QuietPhase, QuietScheduleAdherence},
};

const EDGE_TIMER_MARGIN: Duration = Duration::from_secs(1);

pub(super) struct ManualOverride {
    phase: QuietPhase,
    until: ManualOverrideEnd,
}

#[derive(Debug, Clone)]
pub(super) enum ManualOverrideEnd {
    ScheduleEdge(DateTime<Local>),
    At(DateTime<Local>),
    NextToggle,
    WhileHeld(BTreeSet<String>),
}

impl ManualOverrideEnd {
    fn deadline(&self) -> Option<DateTime<Local>> {
        match self {
            ManualOverrideEnd::ScheduleEdge(until) | ManualOverrideEnd::At(until) => Some(*until),
            ManualOverrideEnd::NextToggle | ManualOverrideEnd::WhileHeld(_) => None,
        }
    }
}

const fn requested_phase(state: QuietState) -> QuietPhase {
    match state {
        QuietState::Quiet => QuietPhase::Active,
        QuietState::Audible => QuietPhase::Inactive,
    }
}

const fn reported_state(phase: QuietPhase) -> QuietState {
    match phase {
        QuietPhase::Active => QuietState::Quiet,
        QuietPhase::Inactive => QuietState::Audible,
    }
}

pub(super) enum QuietControl {
    Scheduled,
    Manual(ManualOverride),
}

pub(super) struct ArmedEdge {
    at: DateTime<Local>,
    _timer: task::Handle,
}

pub(super) enum EdgeTimer {
    Disarmed,
    Armed(ArmedEdge),
}

impl QuietScheduleGroup {
    pub(super) fn manual_at(&self, now: DateTime<Local>) -> Option<QuietPhase> {
        let QuietControl::Manual(manual) = &self.control else {
            return None;
        };
        match manual.until.deadline() {
            Some(until) if now >= until => None,
            Some(_) | None => Some(manual.phase),
        }
    }

    pub(super) fn phase_at(&self, now: DateTime<Local>) -> QuietPhase {
        if let Some(manual_phase) = self.manual_at(now) {
            manual_phase
        } else {
            match self.follow_schedule.schedule_adherence {
                QuietScheduleAdherence::Followed => self.window().phase_at(now),
                QuietScheduleAdherence::Ignored => QuietPhase::Inactive,
            }
        }
    }

    pub(super) fn next_change(&self, now: DateTime<Local>) -> Option<DateTime<Local>> {
        let manual_expiry = match &self.control {
            QuietControl::Manual(manual) => manual.until.deadline(),
            QuietControl::Scheduled => None,
        };
        let scheduled = match self.follow_schedule.schedule_adherence {
            QuietScheduleAdherence::Followed => Some(self.window().next_edge(now)),
            QuietScheduleAdherence::Ignored => None,
        };
        [manual_expiry, scheduled].into_iter().flatten().min()
    }

    pub(super) fn toggle_quiet_now(&mut self, now: DateTime<Local>) {
        let phase = self.phase_at(now).opposite();
        self.override_until_schedule_edge(phase, now);
    }

    fn override_until_schedule_edge(&mut self, phase: QuietPhase, now: DateTime<Local>) {
        let until = match self.follow_schedule.schedule_adherence {
            QuietScheduleAdherence::Followed => ManualOverrideEnd::ScheduleEdge(
                self.window().next_transition_into(phase.opposite(), now),
            ),
            QuietScheduleAdherence::Ignored => ManualOverrideEnd::NextToggle,
        };
        self.control = QuietControl::Manual(ManualOverride { phase, until });
    }

    pub(super) fn follow_request(&mut self, request: QuietRequest, now: DateTime<Local>) {
        match request {
            QuietRequest::Set {
                state,
                end: QuietRequestEnd::NextScheduleEdge,
            } => self.override_until_schedule_edge(requested_phase(state), now),
            QuietRequest::Set {
                state,
                end: QuietRequestEnd::At(until),
            } => {
                self.control = QuietControl::Manual(ManualOverride {
                    phase: requested_phase(state),
                    until: ManualOverrideEnd::At(until),
                });
            }
            QuietRequest::FollowSchedule => self.control = QuietControl::Scheduled,
            QuietRequest::Hold { holder } => self.add_quiet_holder(holder),
            QuietRequest::HolderLeft(holder) => self.release_quiet_holder(&holder),
        }
    }

    fn add_quiet_holder(&mut self, holder: String) {
        if let QuietControl::Manual(ManualOverride {
            until: ManualOverrideEnd::WhileHeld(holders),
            ..
        }) = &mut self.control
        {
            holders.insert(holder);
            return;
        }
        self.control = QuietControl::Manual(ManualOverride {
            phase: QuietPhase::Active,
            until: ManualOverrideEnd::WhileHeld(BTreeSet::from([holder])),
        });
    }

    fn release_quiet_holder(&mut self, holder: &str) {
        let QuietControl::Manual(ManualOverride {
            until: ManualOverrideEnd::WhileHeld(holders),
            ..
        }) = &mut self.control
        else {
            return;
        };
        holders.remove(holder);
        if holders.is_empty() {
            self.control = QuietControl::Scheduled;
        }
    }

    pub(super) fn quiet_status(&self, now: DateTime<Local>) -> QuietStatus {
        let control = match self.manual_at(now) {
            None => QuietControlSource::Schedule,
            Some(_) => match &self.control {
                QuietControl::Manual(ManualOverride {
                    until: ManualOverrideEnd::WhileHeld(_),
                    ..
                }) => QuietControlSource::Held,
                QuietControl::Manual(_) | QuietControl::Scheduled => QuietControlSource::Manual,
            },
        };
        let end = match self.next_change(now) {
            Some(change_at) if control != QuietControlSource::Held => QuietStatusEnd::At(change_at),
            _ => QuietStatusEnd::Unbounded,
        };
        QuietStatus {
            state: reported_state(self.phase_at(now)),
            control,
            end,
        }
    }

    pub(super) fn rearm_edge(&mut self, now: DateTime<Local>) -> Task<QuietScheduleMessage> {
        let upcoming = self.next_change(now);
        let Some(at) = upcoming else {
            self.edge_timer = EdgeTimer::Disarmed;
            return Task::none();
        };
        if let EdgeTimer::Armed(armed) = &self.edge_timer
            && armed.at == at
        {
            return Task::none();
        }
        let remaining = (at - now)
            .max(TimeDelta::zero())
            .to_std()
            .expect("a non-negative time delta fits a std duration");
        let (timer, handle) =
            Task::future(async move { sleep(remaining + EDGE_TIMER_MARGIN).await })
                .map(|()| QuietScheduleMessage::EdgeDue)
                .abortable();
        self.edge_timer = EdgeTimer::Armed(ArmedEdge {
            at,
            _timer: handle.abort_on_drop(),
        });
        timer
    }
}
