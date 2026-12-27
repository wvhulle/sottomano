use iced::advanced::{Layout, Shell};

use super::{
    NEGLIGIBLE_SCROLL_PX, ScrollSelection, SelectionFollowingScroll,
    kinetic_glide::KineticGlide,
    scroller_state::{ScrollerState, content_layout},
};

#[derive(Debug, Clone, Copy)]
struct SelectedSpan {
    start: f32,
    end: f32,
}

impl SelectedSpan {
    fn offset_clear_of_fades(self, offset: f32, visible_span: f32, fade_extent: f32) -> f32 {
        if self.start < offset + fade_extent {
            self.start - fade_extent
        } else if self.end > offset + visible_span - fade_extent {
            self.end - visible_span + fade_extent
        } else {
            offset
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FollowedSelection {
    AwaitingJump,
    FollowedAt(usize),
}

impl<Message, Shown> SelectionFollowingScroll<'_, Message, Shown> {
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
}
