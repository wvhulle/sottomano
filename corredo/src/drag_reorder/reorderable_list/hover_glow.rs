use iced::{
    Animation, Rectangle, Theme,
    mouse::Cursor,
    time::{Duration, Instant},
};

use super::{
    slot_underlay::{PaintedRow, SlotPainter},
    travelling_highlight::{HighlightMark, fill_slot_mark},
};
use crate::{
    orientation::Axis,
    theming::background_strong_color,
    transitions::{MotionState, combined_motion, eased_animation},
};

pub(super) struct HoverGlow {
    pub(super) pager_axis: Axis,
    pub(super) fade_duration: Duration,
    pub(super) slot_marks: Vec<HighlightMark>,
}

pub(super) struct SlotGlow {
    fade: Animation<bool>,
    level: f32,
}

impl HoverGlow {
    fn pointed_slot(&self, child_bounds: &[Rectangle], cursor: Cursor) -> Option<usize> {
        let pointer = cursor.position()?;
        child_bounds
            .iter()
            .take(self.slot_marks.len())
            .position(|slot| slot.contains(pointer))
    }
}

impl SlotPainter for HoverGlow {
    type PainterState = Vec<SlotGlow>;

    fn advance(
        &self,
        slot_glows: &mut Vec<SlotGlow>,
        child_bounds: &[Rectangle],
        _row_bounds: Rectangle,
        cursor: Cursor,
        now: Instant,
    ) -> MotionState {
        let pointed_slot = self.pointed_slot(child_bounds, cursor);
        slot_glows.resize_with(self.slot_marks.len(), || SlotGlow {
            fade: eased_animation(false, self.fade_duration),
            level: 0.0,
        });
        for (slot_position, slot_glow) in slot_glows.iter_mut().enumerate() {
            slot_glow
                .fade
                .go_mut(pointed_slot == Some(slot_position), now);
            slot_glow.level = slot_glow.fade.interpolate(0.0, 1.0, now);
        }
        combined_motion(slot_glows.iter().map(|slot_glow| &slot_glow.fade), now)
    }

    fn pointer_motion(
        &self,
        slot_glows: &Vec<SlotGlow>,
        child_bounds: &[Rectangle],
        cursor: Cursor,
    ) -> MotionState {
        let pointed_slot = self.pointed_slot(child_bounds, cursor);
        let glows_follow_pointer = (0..self.slot_marks.len()).all(|slot_position| {
            let pointed = pointed_slot == Some(slot_position);
            slot_glows
                .get(slot_position)
                .map_or(!pointed, |slot_glow| slot_glow.fade.value() == pointed)
        });
        if glows_follow_pointer {
            MotionState::Settled
        } else {
            MotionState::Moving
        }
    }

    fn draw_under(
        &self,
        painted_row: PaintedRow<'_, Vec<SlotGlow>>,
        renderer: &mut iced::Renderer,
        theme: &Theme,
    ) {
        let glow_color = background_strong_color(theme);
        for ((slot_glow, slot_mark), slot) in painted_row
            .painter_state
            .iter()
            .zip(&self.slot_marks)
            .zip(painted_row.child_bounds)
            .filter(|((slot_glow, _), _)| slot_glow.level > 0.0)
        {
            fill_slot_mark(
                renderer,
                slot_mark,
                self.pager_axis,
                painted_row.row_bounds,
                *slot,
                glow_color.scale_alpha(slot_glow.level),
            );
        }
    }
}
