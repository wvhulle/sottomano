use iced::{
    advanced::{Layout, Shell, mouse},
    time::Duration,
};
use iced_exwlshell::gesture::{self, Source};

use super::{SelectionFollowingScroll, kinetic_glide::KineticGlide, scroller_state::ScrollerState};
use crate::orientation::Axis;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScrollAxes {
    #[default]
    AlongOrVertical,
    AlongOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FingerGesture {
    Unowned,
    Owned,
}

impl Axis {
    fn scroll_travel(
        self,
        delta: mouse::ScrollDelta,
        line_travel_px: f32,
        scroll_axes: ScrollAxes,
    ) -> f32 {
        let (horizontal, vertical, step) = match delta {
            mouse::ScrollDelta::Lines { x, y } => (x, y, line_travel_px),
            mouse::ScrollDelta::Pixels { x, y } => (x, y, 1.0),
        };
        let along_axis = match (self, scroll_axes) {
            (Self::Horizontal, ScrollAxes::AlongOnly) => horizontal,
            (Self::Horizontal, ScrollAxes::AlongOrVertical)
                if horizontal.abs() >= vertical.abs() =>
            {
                horizontal
            }
            (Self::Horizontal, ScrollAxes::AlongOrVertical) | (Self::Vertical, _) => vertical,
        };
        along_axis * step
    }
}

fn finger_frame_time() -> Option<Duration> {
    let scroll_frame = gesture::current()?;
    if scroll_frame.source != Some(Source::Finger) {
        return None;
    }
    let frame_time_ms = scroll_frame.time?;
    Some(Duration::from_millis(u64::from(frame_time_ms)))
}

impl<Shown> ScrollerState<Shown> {
    pub(super) fn finger_gesture(&self) -> FingerGesture {
        match finger_frame_time() {
            Some(frame_time) => self.finger_scroll_history.gesture_at(frame_time),
            None => FingerGesture::Unowned,
        }
    }

    fn track_finger_scroll(&mut self, travel_px: f32) {
        let Some(frame_time) = finger_frame_time() else {
            return;
        };
        self.finger_scroll_history.record(travel_px, frame_time);
        self.gesture_receiver.claim();
    }
}

impl<Message, Shown> SelectionFollowingScroll<'_, Message, Shown> {
    pub(super) fn scroll_by_device(
        &self,
        state: &mut ScrollerState<Shown>,
        layout: Layout<'_>,
        delta: mouse::ScrollDelta,
        shell: &mut Shell<'_, Message>,
    ) {
        state.kinetic_glide = KineticGlide::Resting;
        let current = state.scroll_motion.target_offset;
        let next = (current
            - self
                .axis
                .scroll_travel(delta, self.wheel_line_travel_px, self.scroll_axes))
        .clamp(0.0, self.max_offset(layout));
        if (next - current).abs() <= f32::EPSILON {
            if state.finger_gesture() == FingerGesture::Owned {
                state.track_finger_scroll(0.0);
                shell.capture_event();
            }
            return;
        }
        state.track_finger_scroll(next - current);
        if matches!(delta, mouse::ScrollDelta::Pixels { .. }) {
            state.scroll_motion.jump_to(next);
            shell.invalidate_layout();
        }
        self.scroll_to(state, next, shell);
        shell.capture_event();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE_TRAVEL_PX: f32 = 60.0;

    fn pixels(horizontal_px: f32, vertical_px: f32) -> mouse::ScrollDelta {
        mouse::ScrollDelta::Pixels {
            x: horizontal_px,
            y: vertical_px,
        }
    }

    #[test]
    fn horizontal_scroller_follows_the_larger_component() {
        let travel = |delta| {
            Axis::Horizontal.scroll_travel(delta, LINE_TRAVEL_PX, ScrollAxes::AlongOrVertical)
        };
        assert!((travel(pixels(1.0, -30.0)) + 30.0).abs() < f32::EPSILON);
        assert!((travel(pixels(-30.0, 1.0)) + 30.0).abs() < f32::EPSILON);
    }

    #[test]
    fn along_only_ignores_vertical_travel() {
        let travel = Axis::Horizontal.scroll_travel(
            pixels(1.0, -30.0),
            LINE_TRAVEL_PX,
            ScrollAxes::AlongOnly,
        );
        assert!((travel - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn wheel_lines_travel_by_the_line_size() {
        let travel = Axis::Vertical.scroll_travel(
            mouse::ScrollDelta::Lines { x: 0.0, y: -2.0 },
            LINE_TRAVEL_PX,
            ScrollAxes::AlongOrVertical,
        );
        assert!((travel + 120.0).abs() < f32::EPSILON);
    }
}
