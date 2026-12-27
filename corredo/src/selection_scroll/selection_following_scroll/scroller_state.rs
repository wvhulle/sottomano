use iced::{
    advanced::{Layout, Shell},
    mouse::Cursor,
};
use iced_exwlshell::gesture::GestureReceiver;

use super::{
    ScrollOwnership, SelectionFollowingScroll,
    kinetic_glide::{FingerScrollHistory, KineticGlide},
    scroll_motion::ScrollMotion,
    scroll_requests::ScrollRequest,
    selection_following::FollowedSelection,
};
use crate::orientation::Axis;

pub(super) struct ScrollerState<Shown> {
    pub(super) scroll_motion: ScrollMotion,
    pub(super) shown: Shown,
    pub(super) followed_selection: FollowedSelection,
    pub(super) pointer_button: PointerButton,
    pub(super) scroll_request: ScrollRequest,
    pub(super) gesture_receiver: GestureReceiver,
    pub(super) finger_scroll_history: FingerScrollHistory,
    pub(super) kinetic_glide: KineticGlide,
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
}
