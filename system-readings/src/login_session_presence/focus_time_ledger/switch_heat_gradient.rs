use chrono::{DateTime, Utc};
use color::{AlphaColor, Oklab, Srgb};
use sottomano_toml_config::theme::palette::Palette;

use super::{Accounting, time_intervals::TrailingPeriod};

impl Accounting<'_> {
    #[must_use]
    pub fn recent_switches_to(&self, window: u64, now: DateTime<Utc>) -> usize {
        let recent = TrailingPeriod {
            length: self.config.switch_heat_span,
        };
        self.switches_to(window, recent.ending_at(now), now)
    }

    #[must_use]
    pub fn switch_heat_color(
        &self,
        window: u64,
        palette: &Palette,
        now: DateTime<Utc>,
    ) -> Option<AlphaColor<Srgb>> {
        let switches = self.recent_switches_to(window, now);
        (switches > 1).then(|| self.heat_gradient_at(switches, palette))
    }

    #[allow(clippy::cast_precision_loss)]
    fn heat_gradient_at(&self, switches: usize, palette: &Palette) -> AlphaColor<Srgb> {
        let warning = self.config.switch_heat_warning.max(2) as usize;
        let critical = (self.config.switch_heat_critical as usize).max(warning + 1);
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
    cold: AlphaColor<Srgb>,
    hot: AlphaColor<Srgb>,
    progress: f32,
) -> AlphaColor<Srgb> {
    cold.convert::<Oklab>()
        .lerp_rect(hot.convert::<Oklab>(), progress)
        .convert::<Srgb>()
}
