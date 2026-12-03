use corredo::{
    theming::{primary_color, text_color},
    value_controls::{SliderAccents, SliderLook},
};
use iced::{Color, Theme};
use sottomano_surfaces::shell_theme::indicator_state::{Activity, IndicatorState};
use sottomano_toml_config::{Config, severity::Severity};

fn accent_for_level(level: Severity, normal: fn(&Theme) -> Color) -> Box<dyn Fn(&Theme) -> Color> {
    Box::new(move |theme| match level {
        Severity::Quiet | Severity::Normal => normal(theme),
        severity @ (Severity::Good | Severity::Warning | Severity::Critical) => IndicatorState {
            activity: Activity::On,
            severity,
        }
        .color(theme),
    })
}

#[must_use]
pub fn slider_look(config: &Config, level: Severity) -> SliderLook<'static> {
    SliderLook {
        icon_size_px: config.theme.font.icon_size_px,
        accents: SliderAccents {
            resting: accent_for_level(level, text_color),
            engaged: accent_for_level(level, primary_color),
        },
    }
}
