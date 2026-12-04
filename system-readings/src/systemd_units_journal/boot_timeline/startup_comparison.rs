use std::time::Duration;

use sottomano_toml_config::severity::Severity;
use uom::si::{
    f64::{Ratio, Time},
    ratio::{percent, ratio},
};

use super::boot_stage_phases::{BootStage, OsStartupPhases};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StartupSlowdownThresholds {
    pub warning_percent: u32,
    pub critical_percent: u32,
}

const SHORTEST_NOTICEABLE_SLOWDOWN: Duration = Duration::from_secs(1);

impl StartupSlowdownThresholds {
    fn severity(self, slowdown: Duration, change: Ratio) -> Severity {
        if slowdown < SHORTEST_NOTICEABLE_SLOWDOWN {
            Severity::Normal
        } else if change >= Ratio::new::<percent>(f64::from(self.critical_percent)) {
            Severity::Critical
        } else if change >= Ratio::new::<percent>(f64::from(self.warning_percent)) {
            Severity::Warning
        } else {
            Severity::Normal
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DurationComparison {
    pub previous: Duration,
    pub change: Ratio,
    pub severity: Severity,
}

impl DurationComparison {
    fn compared_durations(
        current: Duration,
        previous: Duration,
        thresholds: StartupSlowdownThresholds,
    ) -> Option<Self> {
        let previous_time = Time::try_from(previous)
            .inspect_err(|conversion_failure| {
                tracing::warn!(
                    "startup slowdown: previous duration {previous:?} not convertible: \
                     {conversion_failure:?}"
                );
            })
            .ok()?;
        let current_time = Time::try_from(current)
            .inspect_err(|conversion_failure| {
                tracing::warn!(
                    "startup slowdown: current duration {current:?} not convertible: \
                     {conversion_failure:?}"
                );
            })
            .ok()?;
        let change: Ratio = current_time / previous_time;
        let change = Some(change - Ratio::new::<ratio>(1.0)).filter(|change| change.is_finite())?;
        Some(Self {
            previous,
            change,
            severity: current
                .checked_sub(previous)
                .map_or(Severity::Normal, |slowdown| {
                    thresholds.severity(slowdown, change)
                }),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StageComparison {
    pub stage: BootStage,
    pub comparison: DurationComparison,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StartupComparison {
    pub os_startup: DurationComparison,
    pub stages: Vec<StageComparison>,
}

impl StartupComparison {
    pub(super) fn compared_startups(
        current: OsStartupPhases,
        previous: OsStartupPhases,
        thresholds: StartupSlowdownThresholds,
    ) -> Option<Self> {
        let stages = [BootStage::Kernel, BootStage::Initrd, BootStage::Userspace]
            .into_iter()
            .filter_map(|stage| {
                Some(StageComparison {
                    stage,
                    comparison: DurationComparison::compared_durations(
                        current.stage_duration(stage)?,
                        previous.stage_duration(stage)?,
                        thresholds,
                    )?,
                })
            })
            .collect();
        Some(Self {
            os_startup: DurationComparison::compared_durations(
                current.total(),
                previous.total(),
                thresholds,
            )?,
            stages,
        })
    }

    #[must_use]
    pub fn stage(&self, stage: BootStage) -> Option<&DurationComparison> {
        self.stages
            .iter()
            .find(|stage_comparison| stage_comparison.stage == stage)
            .map(|stage_comparison| &stage_comparison.comparison)
    }
}
