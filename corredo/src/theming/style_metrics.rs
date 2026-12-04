use iced::{Border, Color, Padding, Theme, border};

use crate::theming::secondary_text_color;

pub const SMALL_CORNER_RADIUS_PX: f32 = 2.0;
pub(crate) const PRESSABLE_OUTLINE_PADDING: Padding = Padding {
    top: 1.0,
    right: 4.0,
    bottom: 1.0,
    left: 4.0,
};

#[must_use]
pub fn pill_corners(thickness: f32) -> Border {
    border::rounded(thickness / 2.0)
}

#[must_use]
pub fn thin_outline(color: Color, outline_width: f32) -> Border {
    Border::default().color(color).width(outline_width)
}

#[must_use]
pub fn unlit_track_outline(theme: &Theme, outline_width: f32) -> Border {
    thin_outline(secondary_text_color(theme), outline_width)
}
