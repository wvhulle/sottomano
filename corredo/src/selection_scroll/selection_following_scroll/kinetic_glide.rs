use std::{collections::VecDeque, mem};

use iced::{
    advanced::{Layout, Shell},
    time::{Duration, Instant},
};
use iced_exwlshell::gesture::Gesture;

use super::{
    SelectionFollowingScroll, device_scrolling::FingerGesture, scroller_state::ScrollerState,
};

const GTK_SCROLL_CAPTURE_THRESHOLD: Duration = Duration::from_millis(150);
const GTK_REST_VELOCITY_PX_PER_SECOND: f32 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq)]
struct FingerScrollFrame {
    travel_px: f32,
    frame_time: Duration,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct FingerScrollHistory {
    recent_frames: VecDeque<FingerScrollFrame>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum FingerLift {
    Rested,
    Flung { velocity_px_per_second: f32 },
}

impl FingerScrollHistory {
    pub(super) fn record(&mut self, travel_px: f32, frame_time: Duration) {
        self.recent_frames.retain(|recent_frame| {
            frame_time
                .checked_sub(recent_frame.frame_time)
                .is_some_and(|frame_age| frame_age <= GTK_SCROLL_CAPTURE_THRESHOLD)
        });
        self.recent_frames.push_back(FingerScrollFrame {
            travel_px,
            frame_time,
        });
    }

    pub(super) fn gesture_at(&self, frame_time: Duration) -> FingerGesture {
        let Some(newest_frame) = self.recent_frames.back() else {
            return FingerGesture::Unowned;
        };
        match frame_time.checked_sub(newest_frame.frame_time) {
            Some(pause) if pause <= GTK_SCROLL_CAPTURE_THRESHOLD => FingerGesture::Owned,
            Some(_) | None => FingerGesture::Unowned,
        }
    }

    fn lift(&self, glide_decay: Duration) -> FingerLift {
        if glide_decay.is_zero() {
            return FingerLift::Rested;
        }
        let Some(oldest_frame) = self.recent_frames.front() else {
            return FingerLift::Rested;
        };
        let Some(newest_frame) = self.recent_frames.back() else {
            return FingerLift::Rested;
        };
        let Some(history_span) = newest_frame.frame_time.checked_sub(oldest_frame.frame_time)
        else {
            return FingerLift::Rested;
        };
        if history_span.is_zero() {
            return FingerLift::Rested;
        }
        let travelled_px: f32 = self
            .recent_frames
            .iter()
            .map(|recent_frame| recent_frame.travel_px)
            .sum();
        let velocity_px_per_second = travelled_px / history_span.as_secs_f32();
        if velocity_px_per_second.abs() < GTK_REST_VELOCITY_PX_PER_SECOND {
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
    velocity_px_per_second: f32,
}

impl GlideLaunch {
    fn reach(self, glide_decay: Duration, elapsed: Duration) -> GlideReach {
        let decay_seconds = glide_decay.as_secs_f32();
        let remaining_share = (-elapsed.as_secs_f32() / decay_seconds).exp();
        GlideReach {
            offset: self.launch_offset
                + self.velocity_px_per_second * decay_seconds * (1.0 - remaining_share),
            velocity_px_per_second: self.velocity_px_per_second * remaining_share,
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
                Gesture::Stop(_) => {
                    let finger_lift =
                        mem::take(&mut state.finger_scroll_history).lift(self.glide_decay);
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
        if glide_reach.velocity_px_per_second.abs() < GTK_REST_VELOCITY_PX_PER_SECOND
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

    const GLIDE_DECAY: Duration = Duration::from_millis(250);

    fn recorded_history(frames_ms: &[u64], travel_px: f32) -> FingerScrollHistory {
        let mut finger_scroll_history = FingerScrollHistory::default();
        frames_ms
            .iter()
            .copied()
            .map(Duration::from_millis)
            .for_each(|frame_time| finger_scroll_history.record(travel_px, frame_time));
        finger_scroll_history
    }

    fn flung_velocity(finger_scroll_history: &FingerScrollHistory) -> f32 {
        match finger_scroll_history.lift(GLIDE_DECAY) {
            FingerLift::Flung {
                velocity_px_per_second,
            } => velocity_px_per_second,
            FingerLift::Rested => panic!("the fingers were still moving at the lift"),
        }
    }

    #[test]
    fn velocity_is_travel_over_the_history_span() {
        let finger_scroll_history = recorded_history(&[1000, 1010, 1020, 1030], 5.0);
        assert!((flung_velocity(&finger_scroll_history) - 20.0 / 0.03).abs() < 0.01);
    }

    #[test]
    fn frames_older_than_the_capture_threshold_are_dropped() {
        let finger_scroll_history = recorded_history(&[1000, 1200, 1210], 5.0);
        assert!((flung_velocity(&finger_scroll_history) - 1000.0).abs() < 0.01);
    }

    #[test]
    fn single_frame_or_zero_decay_does_not_fling() {
        assert_eq!(
            recorded_history(&[1000], 5.0).lift(GLIDE_DECAY),
            FingerLift::Rested
        );
        assert_eq!(
            recorded_history(&[1000, 1010], 5.0).lift(Duration::ZERO),
            FingerLift::Rested
        );
    }

    #[test]
    fn gesture_is_owned_until_the_capture_threshold_passes() {
        let finger_scroll_history = recorded_history(&[1000, 1010], 5.0);
        assert_eq!(
            finger_scroll_history.gesture_at(Duration::from_millis(1100)),
            FingerGesture::Owned
        );
        assert_eq!(
            finger_scroll_history.gesture_at(Duration::from_millis(1200)),
            FingerGesture::Unowned
        );
        assert_eq!(
            FingerScrollHistory::default().gesture_at(Duration::from_millis(1000)),
            FingerGesture::Unowned
        );
    }

    #[test]
    fn glide_settles_at_velocity_times_decay() {
        let glide_reach = GlideLaunch {
            launch_offset: 100.0,
            velocity_px_per_second: 500.0,
        }
        .reach(GLIDE_DECAY, Duration::from_secs(60));
        assert!((glide_reach.offset - (100.0 + 500.0 * 0.25)).abs() < 0.01);
        assert!(glide_reach.velocity_px_per_second.abs() < GTK_REST_VELOCITY_PX_PER_SECOND);
    }
}
