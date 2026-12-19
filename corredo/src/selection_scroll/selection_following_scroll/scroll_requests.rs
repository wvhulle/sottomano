use std::mem;

use iced::{
    Rectangle,
    advanced::{Layout, Shell, widget::operation::Scrollable},
    widget::scrollable::{AbsoluteOffset, RelativeOffset},
};

use super::{SelectionFollowingScroll, scroll_offset_steering::ScrollerState};
use crate::orientation::Axis;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) enum ScrollRequest {
    #[default]
    Settled,
    ToAbsolute(AbsoluteOffset<Option<f32>>),
    ToRelative(RelativeOffset<Option<f32>>),
    ByDistance(AbsoluteOffset),
}

impl<Shown> Scrollable for ScrollerState<Shown> {
    fn snap_to(&mut self, offset: RelativeOffset<Option<f32>>) {
        self.scroll_request = ScrollRequest::ToRelative(offset);
    }

    fn scroll_to(&mut self, offset: AbsoluteOffset<Option<f32>>) {
        self.scroll_request = ScrollRequest::ToAbsolute(offset);
    }

    fn scroll_by(
        &mut self,
        offset: AbsoluteOffset,
        _bounds: Rectangle,
        _content_bounds: Rectangle,
    ) {
        self.scroll_request = ScrollRequest::ByDistance(offset);
    }
}

impl Axis {
    fn offset_component<Component>(self, horizontal: Component, vertical: Component) -> Component {
        match self {
            Self::Horizontal => horizontal,
            Self::Vertical => vertical,
        }
    }
}

impl<Message, Shown> SelectionFollowingScroll<'_, Message, Shown> {
    pub(super) fn fulfil_scroll_request(
        &self,
        state: &mut ScrollerState<Shown>,
        layout: Layout<'_>,
        shell: &mut Shell<'_, Message>,
    ) {
        let max_offset = self.max_offset(layout);
        let wanted_offset = match mem::take(&mut state.scroll_request) {
            ScrollRequest::Settled => return,
            ScrollRequest::ToAbsolute(offset) => {
                let Some(offset_px) = self.axis.offset_component(offset.x, offset.y) else {
                    return;
                };
                offset_px
            }
            ScrollRequest::ToRelative(offset) => {
                let Some(fraction) = self.axis.offset_component(offset.x, offset.y) else {
                    return;
                };
                fraction * max_offset
            }
            ScrollRequest::ByDistance(offset) => {
                state.scroll_motion.drawn_offset + self.axis.offset_component(offset.x, offset.y)
            }
        };
        self.scroll_to(state, wanted_offset.clamp(0.0, max_offset), shell);
    }
}
