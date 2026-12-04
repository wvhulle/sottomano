use std::mem::replace;

use iced::{
    Animation, Rectangle,
    time::{Duration, Instant},
};

use crate::transitions::{MotionState, eased_animation};

enum MorphPhase {
    Settled,
    AwaitingFrame,
    Running {
        animation: Animation<bool>,
        now: Instant,
    },
}

pub struct RectangleMorph {
    from: Rectangle,
    pub current: Rectangle,
    phase: MorphPhase,
}

impl Default for RectangleMorph {
    fn default() -> Self {
        Self {
            from: Rectangle::default(),
            current: Rectangle::default(),
            phase: MorphPhase::Settled,
        }
    }
}

impl RectangleMorph {
    pub fn begin(&mut self, collapsed: Rectangle) {
        self.from = if self.current.width > 0.0 {
            self.current
        } else {
            collapsed
        };
        self.phase = MorphPhase::AwaitingFrame;
    }

    pub fn tick(&mut self, now: Instant, duration: Duration) {
        self.phase = match replace(&mut self.phase, MorphPhase::Settled) {
            MorphPhase::Settled => MorphPhase::Settled,
            MorphPhase::AwaitingFrame => MorphPhase::Running {
                animation: eased_animation(false, duration).go(true, now),
                now,
            },
            MorphPhase::Running { animation, .. } => MorphPhase::Running { animation, now },
        };
    }

    fn progress(&self) -> f32 {
        match &self.phase {
            MorphPhase::Settled => 1.0,
            MorphPhase::AwaitingFrame => 0.0,
            MorphPhase::Running { animation, now } => animation.interpolate(0.0, 1.0, *now),
        }
    }

    #[must_use]
    pub fn motion_state(&self) -> MotionState {
        if self.progress() >= 1.0 {
            MotionState::Settled
        } else {
            MotionState::Moving
        }
    }

    pub fn follow(&mut self, target: Rectangle) -> Rectangle {
        self.current = interpolated_rectangle(self.from, target, self.progress());
        self.current
    }
}

#[must_use]
pub fn interpolated_rectangle(from: Rectangle, to: Rectangle, fraction: f32) -> Rectangle {
    let mix = |start: f32, end: f32| start + (end - start) * fraction;
    Rectangle {
        x: mix(from.x, to.x),
        y: mix(from.y, to.y),
        width: mix(from.width, to.width),
        height: mix(from.height, to.height),
    }
}
