use std::fmt::{Display, Formatter, Result as FormatResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Quiet,
    #[default]
    Normal,
    Good,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SeverityLimits<Measure> {
    pub warning: Measure,
    pub critical: Measure,
}

impl<Measure> SeverityLimits<Measure> {
    #[must_use]
    pub fn converted<Target: From<Measure>>(self) -> SeverityLimits<Target> {
        SeverityLimits {
            warning: Target::from(self.warning),
            critical: Target::from(self.critical),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Crossing {
    Above,
    AtOrAbove,
    Below,
    AtOrBelow,
}

impl Crossing {
    #[must_use]
    pub fn past<Measure: PartialOrd>(self, measured: &Measure, limit: &Measure) -> bool {
        match self {
            Crossing::Above => measured > limit,
            Crossing::AtOrAbove => measured >= limit,
            Crossing::Below => measured < limit,
            Crossing::AtOrBelow => measured <= limit,
        }
    }

    #[must_use]
    pub fn severity<Measure: PartialOrd>(
        self,
        measured: &Measure,
        limits: &SeverityLimits<Measure>,
    ) -> Severity {
        if self.past(measured, &limits.critical) {
            Severity::Critical
        } else if self.past(measured, &limits.warning) {
            Severity::Warning
        } else {
            Severity::Normal
        }
    }
}

impl Display for Severity {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FormatResult {
        formatter.write_str(match self {
            Severity::Quiet => "quiet",
            Severity::Normal => "normal",
            Severity::Good => "good",
            Severity::Warning => "warning",
            Severity::Critical => "critical",
        })
    }
}

impl Display for Crossing {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FormatResult {
        formatter.write_str(match self {
            Crossing::Above => "above",
            Crossing::AtOrAbove => "at or above",
            Crossing::Below => "below",
            Crossing::AtOrBelow => "at or below",
        })
    }
}

#[cfg(test)]
mod crossing_tests {
    use super::{Crossing, Severity, SeverityLimits};

    #[test]
    fn rising_values_cross_upward_limits() {
        let limits = SeverityLimits {
            warning: 75,
            critical: 90,
        };
        assert_eq!(Crossing::Above.severity(&75, &limits), Severity::Normal);
        assert_eq!(Crossing::Above.severity(&76, &limits), Severity::Warning);
        assert_eq!(Crossing::Above.severity(&91, &limits), Severity::Critical);
    }

    #[test]
    fn falling_values_cross_downward_limits() {
        let limits = SeverityLimits {
            warning: 20,
            critical: 10,
        };
        assert_eq!(Crossing::Below.severity(&20, &limits), Severity::Normal);
        assert_eq!(Crossing::Below.severity(&19, &limits), Severity::Warning);
        assert_eq!(Crossing::Below.severity(&9, &limits), Severity::Critical);
    }
}
