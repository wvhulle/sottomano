use std::convert::identity;

use iced::{
    Animation,
    advanced::{Layout, Shell},
    mouse::Cursor,
    time::{Duration, Instant},
};

use super::{SelectionFollowingScroll, scroller_state::ScrollerState};
use crate::{
    pointer_hover::{PointerHover, hover_over_bounds},
    transitions::{MotionState, combined_motion, eased_animation},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollPacing {
    Instant,
    Eased(Duration),
}

impl ScrollPacing {
    fn travel_duration(self) -> Duration {
        match self {
            Self::Instant => Duration::ZERO,
            Self::Eased(duration) => duration,
        }
    }
}

fn travel_resting_at(offset: f32, pacing: ScrollPacing) -> Animation<f32> {
    eased_animation(offset, pacing.travel_duration())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OffsetChange {
    Moved,
    Unchanged,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct ScrollFrame {
    pub now: Instant,
    pub max_offset: f32,
    pub pointer_hover: PointerHover,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum HoverHold {
    Released,
    HeldAt(f32),
}

pub(super) struct ScrollMotion {
    pacing: ScrollPacing,
    travel: Animation<f32>,
    pub(super) target_offset: f32,
    pub(super) drawn_offset: f32,
    hover_hold: HoverHold,
}

impl ScrollMotion {
    pub(super) fn resting_at(offset: f32, pacing: ScrollPacing) -> Self {
        Self {
            pacing,
            travel: travel_resting_at(offset, pacing),
            target_offset: offset,
            drawn_offset: offset,
            hover_hold: HoverHold::Released,
        }
    }

    pub(super) fn set_target(&mut self, offset: f32) {
        self.target_offset = offset;
    }

    pub(super) fn jump_to(&mut self, offset: f32) {
        *self = Self::resting_at(offset, self.pacing);
    }

    pub(super) fn apply_pacing(&mut self, pacing: ScrollPacing) {
        if self.pacing != pacing {
            *self = Self::resting_at(self.target_offset, pacing);
        }
    }

    pub(super) fn settle_if_instant(&mut self, max_offset: f32) {
        if self.pacing.travel_duration().is_zero() {
            self.jump_to(self.target_offset.clamp(0.0, max_offset));
        }
    }

    pub(super) fn travel_state(&self, now: Instant) -> MotionState {
        combined_motion([&self.travel], now)
    }

    pub(super) fn hover_drift(&self) -> f32 {
        match self.hover_hold {
            HoverHold::Released => 0.0,
            HoverHold::HeldAt(held_offset) => held_offset - self.drawn_offset,
        }
    }

    pub(super) fn advance(&mut self, frame: ScrollFrame) -> OffsetChange {
        let ScrollFrame {
            now,
            max_offset,
            pointer_hover,
        } = frame;
        let previously_drawn = self.drawn_offset;
        self.target_offset = self.target_offset.clamp(0.0, max_offset);
        self.settle_if_instant(max_offset);
        if (self.travel.value() - self.target_offset).abs() > f32::EPSILON {
            if !self.travel.is_animating(now) {
                self.hover_hold = match pointer_hover {
                    PointerHover::Over => HoverHold::HeldAt(self.drawn_offset),
                    PointerHover::Outside => HoverHold::Released,
                };
            }
            self.travel.go_mut(self.target_offset, now);
        }
        self.drawn_offset = self
            .travel
            .interpolate_with(identity, now)
            .clamp(0.0, max_offset);
        self.hover_hold = match (self.hover_hold, pointer_hover) {
            (HoverHold::HeldAt(held_offset), PointerHover::Over)
                if self.travel.is_animating(now) =>
            {
                HoverHold::HeldAt(held_offset.clamp(0.0, max_offset))
            }
            (HoverHold::HeldAt(_) | HoverHold::Released, _) => HoverHold::Released,
        };
        if (self.drawn_offset - previously_drawn).abs() > f32::EPSILON {
            OffsetChange::Moved
        } else {
            OffsetChange::Unchanged
        }
    }
}

impl<Message, Shown> SelectionFollowingScroll<'_, Message, Shown> {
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
}
