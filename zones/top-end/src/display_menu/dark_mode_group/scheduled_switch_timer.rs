use chrono::{DateTime, TimeDelta, Utc};
use iced::{Task, task};
use sottomano_surfaces::background_runtime::clock::Clock;
use tokio::time::sleep;

use super::{
    DarkModeMessage, SWITCH_TIMER_MARGIN, auto_switch_schedule::ScheduleStatus,
    dark_mode_control::DarkModeControl,
};

pub(super) enum SwitchTimer {
    Unarmed,
    Armed(ArmedSwitch),
}

pub(super) struct ArmedSwitch {
    at: DateTime<Utc>,
    _timer: task::Handle,
}

impl DarkModeControl {
    fn upcoming_switch(&self, clock: Clock) -> Option<DateTime<Utc>> {
        match self.readings.auto_switch.status_at(clock.utc()) {
            ScheduleStatus::Following { upcoming, .. } => Some(upcoming.switch_time),
            ScheduleStatus::Disarmed
            | ScheduleStatus::AwaitingLocationFix
            | ScheduleStatus::NoSunEvents => None,
        }
    }

    pub(super) fn rearm_switch(&mut self, clock: Clock) -> Task<DarkModeMessage> {
        let Some(at) = self.upcoming_switch(clock) else {
            self.switch_timer = SwitchTimer::Unarmed;
            return Task::none();
        };
        if let SwitchTimer::Armed(armed) = &self.switch_timer
            && armed.at == at
        {
            return Task::none();
        }
        let remaining = (at - clock.utc())
            .max(TimeDelta::zero())
            .to_std()
            .expect("a non-negative time delta fits a std duration");
        let (timer, handle) =
            Task::future(async move { sleep(remaining + SWITCH_TIMER_MARGIN).await })
                .map(|()| DarkModeMessage::SwitchDue)
                .abortable();
        self.switch_timer = SwitchTimer::Armed(ArmedSwitch {
            at,
            _timer: handle.abort_on_drop(),
        });
        timer
    }
}
