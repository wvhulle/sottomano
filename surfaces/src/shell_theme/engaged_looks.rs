use corredo::engagement::Engagement;
use iced::Element;
use sottomano_toml_config::theme::font::ResolvedFont;

use crate::{
    glyph_icons::icon_glyph::IconGlyph,
    icon_catalog::drawable_icon_catalog::ShownIcon,
    shell_theme::{
        alert_recovery::ShownLook,
        status_look::Activity,
        themed_text::{panel_text, resolved_font_faces},
    },
};

#[must_use]
pub fn status_glyph<'view, Message: 'view>(
    glyph: IconGlyph,
    look: impl Into<ShownLook>,
    side_px: f32,
) -> Element<'view, Message> {
    let look = look.into();
    glyph
        .with_weight(look.look.activity.weight())
        .view(side_px, look.glyph_color())
}

pub fn glyph_looks<'view, Message: 'view>(
    glyph: IconGlyph,
    look: impl Into<ShownLook>,
    side_px: f32,
) -> impl Fn(Engagement) -> Element<'view, Message> + 'view {
    let look = look.into();
    move |engagement| status_glyph(glyph, look.engaged_as(engagement), side_px)
}

pub fn shown_icon_looks<'view, Message: 'view>(
    icon: ShownIcon,
    side_px: f32,
) -> impl Fn(Engagement) -> Element<'view, Message> + 'view {
    move |_engagement| icon.view(side_px)
}

pub fn label_looks<'view, Message: 'view>(
    label: String,
    font: &ResolvedFont,
    look: impl Into<ShownLook>,
) -> impl Fn(Engagement) -> Element<'view, Message> + 'view {
    let font = font.clone();
    let look = look.into();
    move |engagement| {
        let label_text = panel_text(&font, label.clone()).style(look.text_style());
        match look.engaged_as(engagement).look.activity {
            Activity::Engaged => label_text.font(resolved_font_faces(&font).bold).into(),
            Activity::Off | Activity::Pending | Activity::On => label_text.into(),
        }
    }
}
