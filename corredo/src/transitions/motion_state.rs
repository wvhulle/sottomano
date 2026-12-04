use iced::{
    Animation,
    animation::{Easing, Float},
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionState {
    Moving,
    Settled,
}

impl MotionState {
    #[must_use]
    pub fn moving_with(self, other_motion: MotionState) -> MotionState {
        if self == MotionState::Moving || other_motion == MotionState::Moving {
            MotionState::Moving
        } else {
            MotionState::Settled
        }
    }
}

pub(crate) fn eased_animation<AnimatedValue>(
    resting_value: AnimatedValue,
    duration: Duration,
) -> Animation<AnimatedValue>
where
    AnimatedValue: Clone + Copy + PartialEq + Float,
{
    Animation::new(resting_value)
        .easing(Easing::EaseOutCubic)
        .duration(duration)
}

pub(crate) fn combined_motion<'animation, AnimatedValue>(
    animations: impl IntoIterator<Item = &'animation Animation<AnimatedValue>>,
    now: Instant,
) -> MotionState
where
    AnimatedValue: Clone + Copy + PartialEq + Float + 'animation,
{
    if animations
        .into_iter()
        .any(|animation| animation.is_animating(now))
    {
        MotionState::Moving
    } else {
        MotionState::Settled
    }
}
