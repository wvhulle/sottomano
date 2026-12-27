use iced::time::Duration;

use super::{ScrollOwnership, ScrollPacing, ScrollSelection, SelectionFollowingScroll, WheelAxes};
use crate::selection_scroll::edge_alpha_fade::ScrollEdgeFade;

impl<'view, Message: 'view, Shown> SelectionFollowingScroll<'view, Message, Shown> {
    #[must_use]
    pub fn edge_fade(self, edge_fade: ScrollEdgeFade) -> Self {
        Self { edge_fade, ..self }
    }

    #[must_use]
    pub fn wheel_line_travel(self, wheel_line_travel_px: f32) -> Self {
        Self {
            wheel_line_travel_px,
            ..self
        }
    }

    #[must_use]
    pub fn wheel_axes(self, wheel_axes: WheelAxes) -> Self {
        Self { wheel_axes, ..self }
    }

    #[must_use]
    pub fn paced(self, pacing: ScrollPacing) -> Self {
        Self { pacing, ..self }
    }

    #[must_use]
    pub fn kinetic_glide(self, glide_decay: Duration) -> Self {
        Self {
            glide_decay,
            ..self
        }
    }

    #[must_use]
    pub fn selected(self, selected_position: usize) -> Self {
        Self {
            selection: ScrollSelection::SelectedAt(selected_position),
            ..self
        }
    }

    #[must_use]
    pub fn showing<Identity>(
        self,
        shown: Identity,
    ) -> SelectionFollowingScroll<'view, Message, Identity> {
        SelectionFollowingScroll {
            content: self.content,
            axis: self.axis,
            edge_fade: self.edge_fade,
            pacing: self.pacing,
            glide_decay: self.glide_decay,
            wheel_line_travel_px: self.wheel_line_travel_px,
            wheel_axes: self.wheel_axes,
            ownership: self.ownership,
            selection: self.selection,
            shown,
        }
    }

    #[must_use]
    pub fn controlled(self, offset: f32, on_scroll: impl Fn(f32) -> Message + 'view) -> Self {
        Self {
            ownership: ScrollOwnership::Controlled {
                offset,
                on_scroll: Box::new(on_scroll),
            },
            ..self
        }
    }
}
