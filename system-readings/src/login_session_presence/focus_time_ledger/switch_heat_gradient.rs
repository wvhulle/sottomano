use chrono::{DateTime, Utc};
use color::{Oklab, OpaqueColor, Srgb};
use sottomano_compositor_model::{compositor_ids::WindowId, compositor_styling_model::WindowHeat};
use sottomano_toml_config::theme::palette::Palette;

use super::{Accounting, time_intervals::TrailingPeriod};

const FIRST_HEATED_SWITCH: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeatGradientStep {
    pub recent_switches: usize,
    pub color: OpaqueColor<Srgb>,
}

impl Accounting<'_> {
    #[must_use]
    pub fn recent_switches_to(&self, window: WindowId, now: DateTime<Utc>) -> usize {
        let recent = TrailingPeriod {
            length: self.config.switch_heat_span,
        };
        self.switches_to(window, recent.ending_at(now), now)
    }

    #[must_use]
    pub fn window_heat(&self, window: WindowId, now: DateTime<Utc>) -> WindowHeat {
        let recent_switches = self.recent_switches_to(window, now);
        if recent_switches < FIRST_HEATED_SWITCH {
            return WindowHeat::Cold;
        }
        WindowHeat::Heated {
            recent_switches: recent_switches.min(self.critical_switches()),
        }
    }

    #[must_use]
    pub fn heat_gradient_steps(&self, palette: &Palette) -> Vec<HeatGradientStep> {
        (FIRST_HEATED_SWITCH..=self.critical_switches())
            .map(|recent_switches| HeatGradientStep {
                recent_switches,
                color: self.heat_gradient_at(recent_switches, palette),
            })
            .collect()
    }

    fn warning_switches(&self) -> usize {
        self.config.switch_heat_warning.max(2) as usize
    }

    fn critical_switches(&self) -> usize {
        (self.config.switch_heat_critical as usize).max(self.warning_switches() + 1)
    }

    #[allow(clippy::cast_precision_loss)]
    fn heat_gradient_at(&self, switches: usize, palette: &Palette) -> OpaqueColor<Srgb> {
        let warning = self.warning_switches();
        let critical = self.critical_switches();
        let progress_between = |from: usize, until: usize| {
            (switches.clamp(from, until) - from) as f32 / (until - from) as f32
        };
        if switches < warning {
            blended_in_oklab(
                palette.background,
                palette.warning,
                progress_between(1, warning),
            )
        } else {
            blended_in_oklab(
                palette.warning,
                palette.danger,
                progress_between(warning, critical),
            )
        }
    }
}

fn blended_in_oklab(
    cold: OpaqueColor<Srgb>,
    hot: OpaqueColor<Srgb>,
    progress: f32,
) -> OpaqueColor<Srgb> {
    cold.convert::<Oklab>()
        .lerp_rect(hot.convert::<Oklab>(), progress)
        .convert::<Srgb>()
}
