use iced::{
    advanced::{Layout, Shell, mouse},
    mouse::Cursor,
    time::{Duration, Instant},
};
use iced_exwlshell::gesture::{self, GestureReceiver, Source};

use super::{
    NEGLIGIBLE_SCROLL_PX, ScrollOwnership, ScrollSelection, SelectionFollowingScroll, WheelAxes,
    kinetic_glide::{FingerScrollTrack, KineticGlide},
    scroll_motion::{OffsetChange, ScrollFrame, ScrollMotion},
    scroll_requests::ScrollRequest,
};
use crate::{orientation::Axis, pointer_hover::hover_over_bounds, transitions::MotionState};

impl Axis {
    fn wheel_travel(
        self,
        delta: mouse::ScrollDelta,
        line_travel_px: f32,
        wheel_axes: WheelAxes,
    ) -> f32 {
        let (horizontal, vertical, step) = match delta {
            mouse::ScrollDelta::Lines { x, y } => (x, y, line_travel_px),
            mouse::ScrollDelta::Pixels { x, y } => (x, y, 1.0),
        };
        let along_axis = match (self, wheel_axes) {
            (Self::Horizontal, WheelAxes::AlongOnly) => horizontal,
            (Self::Horizontal, WheelAxes::AlongOrVertical) if horizontal != 0.0 => horizontal,
            (Self::Horizontal, WheelAxes::AlongOrVertical) | (Self::Vertical, _) => vertical,
        };
        along_axis * step
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct SelectedSpan {
    pub(super) start: f32,
    pub(super) end: f32,
}

impl SelectedSpan {
    pub(super) fn offset_clear_of_fades(
        self,
        offset: f32,
        visible_span: f32,
        fade_extent: f32,
    ) -> f32 {
        if self.start < offset + fade_extent {
            self.start - fade_extent
        } else if self.end > offset + visible_span - fade_extent {
            self.end - visible_span + fade_extent
        } else {
            offset
        }
    }
}

pub(super) struct ScrollerState<Shown> {
    pub(super) scroll_motion: ScrollMotion,
    pub(super) shown: Shown,
    pub(super) followed_selection: FollowedSelection,
    pub(super) pointer_button: PointerButton,
    pub(super) scroll_request: ScrollRequest,
    pub(super) gesture_receiver: GestureReceiver,
    pub(super) finger_scroll_track: FingerScrollTrack,
    pub(super) kinetic_glide: KineticGlide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FollowedSelection {
    AwaitingJump,
    FollowedAt(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PointerButton {
    Released,
    Held,
}

impl<Shown> ScrollerState<Shown> {
    pub(super) fn content_cursor(&self, axis: Axis, visible_cursor: Cursor) -> Cursor {
        match visible_cursor {
            Cursor::Available(position) if self.pointer_button == PointerButton::Released => {
                Cursor::Available(position + axis.along(self.scroll_motion.hover_drift()))
            }
            Cursor::Available(_) | Cursor::Levitating(_) | Cursor::Unavailable => visible_cursor,
        }
    }
}

impl<Shown> ScrollerState<Shown> {
    fn track_finger_scroll(&mut self, travel_px: f32) {
        let Some(scroll_frame) = gesture::current() else {
            return;
        };
        if scroll_frame.source != Some(Source::Finger) {
            return;
        }
        let Some(frame_time_ms) = scroll_frame.time else {
            return;
        };
        self.finger_scroll_track
            .record(travel_px, Duration::from_millis(u64::from(frame_time_ms)));
        self.gesture_receiver.claim();
    }
}

pub(super) fn content_layout(layout: Layout<'_>) -> Layout<'_> {
    layout.children().next().unwrap()
}

impl<Message, Shown> SelectionFollowingScroll<'_, Message, Shown> {
    pub(super) fn max_offset(&self, layout: Layout<'_>) -> f32 {
        let content_span = self.axis.size_span(content_layout(layout).bounds().size());
        (content_span - self.axis.size_span(layout.bounds().size())).max(0.0)
    }

    pub(super) fn scroll_to(
        &self,
        state: &mut ScrollerState<Shown>,
        offset: f32,
        shell: &mut Shell<'_, Message>,
    ) {
        state.scroll_motion.set_target(offset);
        if let ScrollOwnership::Controlled { on_scroll, .. } = &self.ownership {
            shell.publish(on_scroll(offset));
        }
        shell.request_redraw();
    }

    pub(super) fn advance_scroll(
        &self,
        state: &mut ScrollerState<Shown>,
        layout: Layout<'_>,
        cursor: Cursor,
        now: Instant,
        shell: &mut Shell<'_, Message>,
    ) {
        let offset_change = state.scroll_motion.advance(ScrollFrame {
            now,
            max_offset: self.max_offset(layout),
            pointer_hover: hover_over_bounds(cursor, layout.bounds()),
        });
        if offset_change == OffsetChange::Moved {
            shell.invalidate_layout();
        }
        if state.scroll_motion.travel_state(now) == MotionState::Moving {
            shell.request_redraw();
        }
    }

    pub(super) fn keep_selection_clear_of_fades(
        &self,
        state: &mut ScrollerState<Shown>,
        layout: Layout<'_>,
        shell: &mut Shell<'_, Message>,
    ) {
        let ScrollSelection::SelectedAt(selected_position) = self.selection else {
            return;
        };
        let previously_followed = state.followed_selection;
        if previously_followed == FollowedSelection::FollowedAt(selected_position) {
            return;
        }
        state.followed_selection = FollowedSelection::FollowedAt(selected_position);
        let max_offset = self.max_offset(layout);
        let content = content_layout(layout);
        let Some(selected_node) = content.children().nth(selected_position) else {
            return;
        };
        if max_offset <= 0.0 {
            return;
        }
        let selected_bounds = selected_node.bounds();
        let start = self.axis.point_coordinate(selected_bounds.position())
            - self.axis.point_coordinate(content.bounds().position());
        let visible_span = self.axis.size_span(layout.bounds().size());
        let current = state.scroll_motion.target_offset;
        let target = SelectedSpan {
            start,
            end: start + self.axis.size_span(selected_bounds.size()),
        }
        .offset_clear_of_fades(
            current,
            visible_span,
            self.edge_fade.extent_within(visible_span),
        )
        .clamp(0.0, max_offset);
        if (target - current).abs() <= NEGLIGIBLE_SCROLL_PX {
            return;
        }
        state.kinetic_glide = KineticGlide::Resting;
        if previously_followed == FollowedSelection::AwaitingJump {
            state.scroll_motion.jump_to(target);
            shell.invalidate_layout();
        }
        self.scroll_to(state, target, shell);
    }

    pub(super) fn scroll_by_wheel(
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
                .wheel_travel(delta, self.wheel_line_travel_px, self.wheel_axes))
        .clamp(0.0, self.max_offset(layout));
        if (next - current).abs() <= f32::EPSILON {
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
