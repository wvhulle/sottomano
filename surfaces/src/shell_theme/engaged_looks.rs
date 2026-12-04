use corredo::engagement::Engagement;
use iced::Element;
use sottomano_toml_config::{severity::Severity, theme::font::ResolvedFont};

use crate::{
    glyph_icons::icon_glyph::IconGlyph,
    icon_catalog::drawable_icon_catalog::DrawableIcon,
    shell_theme::{
        status_look::{Activity, StatusLook},
        themed_text::{panel_text, resolved_font_faces},
    },
};

#[must_use]
pub fn status_glyph<'view, Message: 'view>(
    glyph: IconGlyph,
    look: StatusLook,
    side_px: f32,
) -> Element<'view, Message> {
    glyph
        .with_weight(look.weight())
        .view(side_px, look.glyph_color())
}

pub fn glyph_looks<'view, Message: 'view>(
    glyph: IconGlyph,
    look: StatusLook,
    side_px: f32,
) -> impl Fn(Engagement) -> Element<'view, Message> + 'view {
    move |engagement| status_glyph(glyph, look.engaged_as(engagement), side_px)
}

pub fn drawable_looks<'view, Message: 'view>(
    icon: DrawableIcon,
    side_px: f32,
) -> impl Fn(Engagement) -> Element<'view, Message> + 'view {
    move |engagement| icon.view(side_px, image_opacity(engagement))
}

pub fn label_looks<'view, Message: 'view>(
    label: String,
    font: &ResolvedFont,
    look: StatusLook,
) -> impl Fn(Engagement) -> Element<'view, Message> + 'view {
    let font = font.clone();
    move |engagement| {
        let label_text = panel_text(&font, label.clone()).style(look.text_style());
        match look.engaged_as(engagement).activity {
            Activity::Engaged => label_text.font(resolved_font_faces(&font).bold).into(),
            Activity::Off | Activity::Pending | Activity::On => label_text.into(),
        }
    }
}

#[must_use]
pub const fn image_opacity(engagement: Engagement) -> f32 {
    StatusLook {
        activity: Activity::On,
        severity: Severity::Normal,
    }
    .engaged_as(engagement)
    .activity
    .image_opacity()
}
