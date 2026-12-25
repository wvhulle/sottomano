use std::time::{Duration, Instant};

use corredo::{engagement::Engagement, theming::success_color};
use iced::{Color, Theme, widget::text};
use sottomano_toml_config::severity::Severity;

use crate::{background_runtime::clock::Clock, shell_theme::status_look::StatusLook};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AlertRecovery {
    #[default]
    Untroubled,
    Troubled,
    Recovered {
        highlighted_until: Instant,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RecoveryHighlight {
    #[default]
    Highlighted,
    Unhighlighted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RecoveryTint {
    Untinted,
    JustRecovered,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShownLook {
    pub look: StatusLook,
    tint: RecoveryTint,
}

impl From<StatusLook> for ShownLook {
    fn from(look: StatusLook) -> Self {
        Self {
            look,
            tint: RecoveryTint::Untinted,
        }
    }
}

impl ShownLook {
    #[must_use]
    pub const fn engaged_as(self, engagement: Engagement) -> Self {
        Self {
            look: self.look.engaged_as(engagement),
            tint: self.tint,
        }
    }

    #[must_use]
    pub const fn glyph_color(self) -> fn(&Theme) -> Color {
        match (self.tint, self.look.severity) {
            (RecoveryTint::JustRecovered, Severity::Quiet | Severity::Normal) => success_color,
            (RecoveryTint::JustRecovered, Severity::Warning | Severity::Critical)
            | (RecoveryTint::Untinted, _) => self.look.glyph_color(),
        }
    }

    #[must_use]
    pub const fn text_style(self) -> fn(&Theme) -> text::Style {
        match (self.tint, self.look.severity) {
            (RecoveryTint::JustRecovered, Severity::Quiet | Severity::Normal) => text::success,
            (RecoveryTint::JustRecovered, Severity::Warning | Severity::Critical)
            | (RecoveryTint::Untinted, _) => self.look.text_style(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryChange {
    JustRecovered,
    Unchanged,
}

impl AlertRecovery {
    pub fn observe(
        &mut self,
        severity: Severity,
        highlight_duration: Duration,
        clock: Clock,
    ) -> RecoveryChange {
        match (severity, *self) {
            (Severity::Warning | Severity::Critical, _) => {
                *self = AlertRecovery::Troubled;
                RecoveryChange::Unchanged
            }
            (Severity::Quiet | Severity::Normal, AlertRecovery::Troubled) => {
                *self = AlertRecovery::Recovered {
                    highlighted_until: clock.instant + highlight_duration,
                };
                RecoveryChange::JustRecovered
            }
            (
                Severity::Quiet | Severity::Normal,
                AlertRecovery::Untroubled | AlertRecovery::Recovered { .. },
            ) => RecoveryChange::Unchanged,
        }
    }

    #[must_use]
    pub fn shown_look(self, look: impl Into<StatusLook>, clock: Clock) -> ShownLook {
        let tint = match self {
            AlertRecovery::Recovered { highlighted_until } if clock.instant < highlighted_until => {
                RecoveryTint::JustRecovered
            }
            AlertRecovery::Untroubled
            | AlertRecovery::Troubled
            | AlertRecovery::Recovered { .. } => RecoveryTint::Untinted,
        };
        ShownLook {
            look: look.into(),
            tint,
        }
    }
}

#[cfg(test)]
mod alert_recovery_tests {
    use std::time::Duration;

    use sottomano_toml_config::severity::Severity;

    use super::{AlertRecovery, RecoveryChange, RecoveryTint, ShownLook};
    use crate::{background_runtime::clock::Clock, shell_theme::status_look::StatusLook};

    const HIGHLIGHT_DURATION: Duration = Duration::from_secs(30);

    fn recovered_at(clock: Clock, highlight_duration: Duration) -> AlertRecovery {
        let mut recovery = AlertRecovery::default();
        recovery.observe(Severity::Critical, highlight_duration, clock);
        assert_eq!(
            recovery.observe(Severity::Normal, highlight_duration, clock),
            RecoveryChange::JustRecovered
        );
        recovery
    }

    #[test]
    fn a_healthy_start_is_not_highlighted() {
        let clock = Clock::real();
        let mut recovery = AlertRecovery::default();
        assert_eq!(
            recovery.observe(Severity::Normal, HIGHLIGHT_DURATION, clock),
            RecoveryChange::Unchanged
        );
        assert_eq!(
            recovery.shown_look(Severity::Normal, clock).tint,
            RecoveryTint::Untinted
        );
    }

    #[test]
    fn a_recovery_is_highlighted_until_its_deadline() {
        let clock = Clock::real();
        let recovery = recovered_at(clock, HIGHLIGHT_DURATION);
        assert_eq!(
            recovery.shown_look(Severity::Normal, clock).tint,
            RecoveryTint::JustRecovered
        );
        assert_eq!(
            recovery
                .shown_look(Severity::Normal, clock.advanced(HIGHLIGHT_DURATION))
                .tint,
            RecoveryTint::Untinted
        );
    }

    #[test]
    fn a_plain_look_is_never_tinted() {
        assert_eq!(
            ShownLook::from(StatusLook::default()).tint,
            RecoveryTint::Untinted
        );
    }

    #[test]
    fn repeated_healthy_readings_do_not_extend_the_highlight() {
        let clock = Clock::real();
        let mut recovery = recovered_at(clock, HIGHLIGHT_DURATION);
        recovery.observe(
            Severity::Normal,
            HIGHLIGHT_DURATION,
            clock.advanced(HIGHLIGHT_DURATION / 2),
        );
        assert_eq!(recovery, recovered_at(clock, HIGHLIGHT_DURATION));
    }

    #[test]
    fn a_returning_problem_replaces_the_highlight() {
        let clock = Clock::real();
        let mut recovery = recovered_at(clock, HIGHLIGHT_DURATION);
        recovery.observe(Severity::Warning, HIGHLIGHT_DURATION, clock);
        assert_eq!(
            recovery.shown_look(Severity::Warning, clock),
            ShownLook::from(StatusLook::from(Severity::Warning))
        );
        assert_eq!(recovery, AlertRecovery::Troubled);
    }

    #[test]
    fn a_zero_duration_never_highlights() {
        let clock = Clock::real();
        assert_eq!(
            recovered_at(clock, Duration::ZERO)
                .shown_look(Severity::Normal, clock)
                .tint,
            RecoveryTint::Untinted
        );
    }
}
