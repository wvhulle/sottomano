use corredo::{
    theming::{primary_color, text_color},
    value_controls::{SliderAccents, SliderLook},
};
use iced::{Color, Theme};
use sottomano_surfaces::shell_theme::status_look::StatusLook;
use sottomano_toml_config::{Config, severity::Severity};

fn accent_for_level(level: Severity, normal: fn(&Theme) -> Color) -> Box<dyn Fn(&Theme) -> Color> {
    Box::new(match level {
        Severity::Quiet | Severity::Normal => normal,
        severity @ (Severity::Good | Severity::Warning | Severity::Critical) => StatusLook {
            severity,
            ..StatusLook::default()
        }
        .glyph_color(),
    })
}

#[must_use]
pub fn slider_look(config: &Config, level: Severity) -> SliderLook<'static> {
    SliderLook {
        icon_size_px: config.theme.font.icon_size_px,
        stroke_width_px: config.theme.line_widths.sliders_progress_and_markers,
        accents: SliderAccents {
            resting: accent_for_level(level, text_color),
            engaged: accent_for_level(level, primary_color),
        },
    }
}
