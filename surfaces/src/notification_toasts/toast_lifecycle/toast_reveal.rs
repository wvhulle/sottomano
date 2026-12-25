use corredo::transitions::Program;
use iced::{
    Animation,
    animation::Easing,
    time::{Duration, Instant},
};

use super::ToastPresence;

const SHRUNK_SCALE: f32 = 0.95;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RevealStage {
    Unstarted,
    Shown,
    Withdrawing,
}

pub struct ToastReveal {
    appear: Duration,
    stage: RevealStage,
    visibility: Animation<bool>,
    slot: Animation<bool>,
}

impl ToastReveal {
    #[must_use]
    pub fn unstarted(appear: Duration) -> Self {
        Self {
            appear,
            stage: RevealStage::Unstarted,
            visibility: Animation::new(false),
            slot: Animation::new(false),
        }
    }

    #[must_use]
    pub fn opacity(&self, now: Instant) -> f32 {
        self.visibility.interpolate(0.0, 1.0, now)
    }

    #[must_use]
    pub fn scale(&self, now: Instant) -> f32 {
        self.visibility.interpolate(SHRUNK_SCALE, 1.0, now)
    }

    #[must_use]
    pub fn slot_fraction(&self, now: Instant) -> f32 {
        self.slot.interpolate(0.0, 1.0, now)
    }
}

impl Program for ToastReveal {
    type Value = ToastPresence;

    fn go(&mut self, presence: ToastPresence, now: Instant) {
        match presence {
            ToastPresence::Shown if self.stage != RevealStage::Shown => {
                let appearing = Animation::new(false)
                    .easing(Easing::EaseOutCubic)
                    .duration(self.appear)
                    .go(true, now);
                self.stage = RevealStage::Shown;
                self.visibility = appearing.clone();
                self.slot = appearing;
            }
            ToastPresence::Withdrawing { fade } if self.stage != RevealStage::Withdrawing => {
                self.stage = RevealStage::Withdrawing;
                self.visibility = Animation::new(true)
                    .easing(Easing::EaseIn)
                    .duration(fade)
                    .go(false, now);
                self.slot = Animation::new(true)
                    .easing(Easing::EaseInOut)
                    .very_quick()
                    .delay(fade * 3 / 5)
                    .go(false, now);
            }
            ToastPresence::Shown | ToastPresence::Withdrawing { .. } => {}
        }
    }

    fn is_animating(&self, now: Instant) -> bool {
        self.visibility.is_animating(now) || self.slot.is_animating(now)
    }
}
