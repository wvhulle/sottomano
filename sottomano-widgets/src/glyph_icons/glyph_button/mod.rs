pub const DISABLED_ALPHA: f32 = 0.4;

use corredo::press_actions::flat_button;
use iced::{Color, Element, Theme, widget::button};

use crate::glyph_icons::icon_glyph::IconGlyph;

pub fn glyph_button<'view, Message: Clone + 'view>(
    glyph: impl Into<IconGlyph>,
    size: f32,
    color: impl Fn(&Theme) -> Color + Copy + 'view,
    on_press: Message,
) -> Element<'view, Message> {
    button(glyph.into().view(size, color))
        .padding(0)
        .style(flat_button(color))
        .on_press(on_press)
        .into()
}
