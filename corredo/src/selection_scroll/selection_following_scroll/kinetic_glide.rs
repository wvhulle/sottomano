use std::mem;

use iced::{
    advanced::{Layout, Shell},
    time::{Duration, Instant},
};
use iced_exwlshell::gesture::Gesture;

use super::{
    NEGLIGIBLE_SCROLL_PX, SelectionFollowingScroll, scroll_offset_steering::ScrollerState,
};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) enum FingerScrollTrack {
    #[default]
    Untracked,
    Started {
        frame_time: Duration,
    },
    Moving {
        earlier_frame_time: Duration,
        latest_frame_time: Duration,
        latest_travel_px: f32,
    },
}

impl FingerScrollTrack {
    pub(super) fn record(&mut self, travel_px: f32, frame_time: Duration) {
        *self = match *self {
            Self::Untracked => Self::Started { frame_time },
            Self::Started {
                frame_time: earlier_frame_time,
            }
            | Self::Moving {
                latest_frame_time: earlier_frame_time,
                ..
            } => Self::Moving {
                earlier_frame_time,
                latest_frame_time: frame_time,
                latest_travel_px: travel_px,
            },
        };
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum FingerLift {
    Rested,
    Flung { velocity_px_per_second: f32 },
}

impl FingerScrollTrack {
    fn lift(self, stop_time: Duration, glide_decay: Duration) -> FingerLift {
        let Self::Moving {
            earlier_frame_time,
            latest_travel_px,
            ..
        } = self
        else {
            return FingerLift::Rested;
        };
        let Some(lift_interval) = stop_time.checked_sub(earlier_frame_time) else {
            return FingerLift::Rested;
        };
        if lift_interval.is_zero() {
            return FingerLift::Rested;
        }
        let velocity_px_per_second = latest_travel_px / lift_interval.as_secs_f32();
        if (velocity_px_per_second * glide_decay.as_secs_f32()).abs() <= NEGLIGIBLE_SCROLL_PX {
            return FingerLift::Rested;
        }
        FingerLift::Flung {
            velocity_px_per_second,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct GlideLaunch {
    launch_offset: f32,
    velocity_px_per_second: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct GlideReach {
    offset: f32,
    remaining_travel_px: f32,
}

impl GlideLaunch {
    fn reach(self, glide_decay: Duration, elapsed: Duration) -> GlideReach {
        let decay_seconds = glide_decay.as_secs_f32();
        let total_travel_px = self.velocity_px_per_second * decay_seconds;
        let remaining_share = (-elapsed.as_secs_f32() / decay_seconds).exp();
        GlideReach {
            offset: self.launch_offset + total_travel_px * (1.0 - remaining_share),
            remaining_travel_px: total_travel_px * remaining_share,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum KineticGlide {
    Resting,
    Gliding {
        launched: Instant,
        glide_launch: GlideLaunch,
    },
}

impl<Message, Shown> SelectionFollowingScroll<'_, Message, Shown> {
    pub(super) fn receive_scroll_gestures(&self, state: &mut ScrollerState<Shown>, now: Instant) {
        while let Some(scroll_gesture) = state.gesture_receiver.take() {
            match scroll_gesture {
                Gesture::Stop(scroll_stop) => {
                    let finger_scroll_track = mem::take(&mut state.finger_scroll_track);
                    let Some(stop_time_ms) = scroll_stop.time else {
                        state.kinetic_glide = KineticGlide::Resting;
                        continue;
                    };
                    let finger_lift = finger_scroll_track.lift(
                        Duration::from_millis(u64::from(stop_time_ms)),
                        self.glide_decay,
                    );
                    state.kinetic_glide = match finger_lift {
                        FingerLift::Rested => KineticGlide::Resting,
                        FingerLift::Flung {
                            velocity_px_per_second,
                        } => KineticGlide::Gliding {
                            launched: now,
                            glide_launch: GlideLaunch {
                                launch_offset: state.scroll_motion.target_offset,
                                velocity_px_per_second,
                            },
                        },
                    };
                }
                Gesture::Hold(_) => state.kinetic_glide = KineticGlide::Resting,
                _ => {}
            }
        }
    }

    pub(super) fn advance_kinetic_glide(
        &self,
        state: &mut ScrollerState<Shown>,
        layout: Layout<'_>,
        now: Instant,
        shell: &mut Shell<'_, Message>,
    ) {
        let KineticGlide::Gliding {
            launched,
            glide_launch,
        } = state.kinetic_glide
        else {
            return;
        };
        let Some(elapsed) = now.checked_duration_since(launched) else {
            shell.request_redraw();
            return;
        };
        let glide_reach = glide_launch.reach(self.glide_decay, elapsed);
        let offset = glide_reach.offset.clamp(0.0, self.max_offset(layout));
        if glide_reach.remaining_travel_px.abs() <= NEGLIGIBLE_SCROLL_PX
            || (offset - glide_reach.offset).abs() > f32::EPSILON
        {
            state.kinetic_glide = KineticGlide::Resting;
        }
        state.scroll_motion.jump_to(offset);
        shell.invalidate_layout();
        self.scroll_to(state, offset, shell);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GLIDE_DECAY: Duration = Duration::from_millis(325);
    const PROMPT_LIFT: Duration = Duration::from_millis(1030);
    const LATE_LIFT: Duration = Duration::from_millis(1510);

    fn moving_track(latest_travel_px: f32) -> FingerScrollTrack {
        let mut finger_scroll_track = FingerScrollTrack::Untracked;
        [1000, 1010, 1020]
            .map(Duration::from_millis)
            .into_iter()
            .for_each(|frame_time| finger_scroll_track.record(latest_travel_px, frame_time));
        finger_scroll_track
    }

    fn lift_velocity(stop_time: Duration) -> f32 {
        match moving_track(10.0).lift(stop_time, GLIDE_DECAY) {
            FingerLift::Flung {
                velocity_px_per_second,
            } => velocity_px_per_second,
            FingerLift::Rested => panic!("the fingers were still moving at the lift"),
        }
    }

    #[test]
    fn single_frame_does_not_fling() {
        let mut finger_scroll_track = FingerScrollTrack::Untracked;
        finger_scroll_track.record(12.0, Duration::from_millis(1000));
        assert_eq!(
            finger_scroll_track.lift(PROMPT_LIFT, GLIDE_DECAY),
            FingerLift::Rested
        );
    }

    #[test]
    fn resting_fingers_lift_slower() {
        assert!((lift_velocity(PROMPT_LIFT) - 500.0).abs() < 0.01);
        assert!((lift_velocity(LATE_LIFT) - 20.0).abs() < 0.01);
    }

    #[test]
    fn zero_decay_does_not_fling() {
        assert_eq!(
            moving_track(10.0).lift(PROMPT_LIFT, Duration::ZERO),
            FingerLift::Rested
        );
    }

    #[test]
    fn glide_settles_at_velocity_times_decay() {
        let glide_reach = GlideLaunch {
            launch_offset: 100.0,
            velocity_px_per_second: 500.0,
        }
        .reach(GLIDE_DECAY, Duration::from_secs(60));
        assert!((glide_reach.offset - (100.0 + 500.0 * 0.325)).abs() < 0.01);
        assert!(glide_reach.remaining_travel_px.abs() < NEGLIGIBLE_SCROLL_PX);
    }
}
