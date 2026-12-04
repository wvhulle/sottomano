use super::{FocusSignal, focus_units::Presence};
use crate::login_session_presence::{logind_manager::SleepEdge, wayland_idle_notify::IdleEdge};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenEdge {
    Off,
    On,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LatestAwayReasons {
    idle: IdleEdge,
    sleep: SleepEdge,
    screen_power: ScreenEdge,
}

impl Default for LatestAwayReasons {
    fn default() -> Self {
        Self {
            idle: IdleEdge::Resumed,
            sleep: SleepEdge::Resumed,
            screen_power: ScreenEdge::On,
        }
    }
}

impl LatestAwayReasons {
    pub(super) fn note_signal(&mut self, signal: &FocusSignal) {
        match *signal {
            FocusSignal::Idle(idle) => self.idle = idle,
            FocusSignal::Sleep(sleep) => self.sleep = sleep,
            FocusSignal::ScreenPower(screen_power) => self.screen_power = screen_power,
            FocusSignal::WindowFocused(_) | FocusSignal::NoWindowFocused => {}
        }
    }

    pub(super) fn most_away_presence(self) -> Presence {
        if self.sleep == SleepEdge::Suspending {
            Presence::Asleep
        } else if self.screen_power == ScreenEdge::Off {
            Presence::ScreenOff
        } else if self.idle == IdleEdge::Idled {
            Presence::Idle
        } else {
            Presence::Active
        }
    }
}
