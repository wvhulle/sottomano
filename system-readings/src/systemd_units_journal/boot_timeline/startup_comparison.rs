use std::time::Duration;

use sottomano_toml_config::{
    percentage::Percentage,
    severity::{Crossing, Severity, SeverityLimits},
};
use uom::si::{
    f64::{Ratio, Time},
    ratio::ratio,
};

use super::boot_stage_phases::{BootStage, OsStartupPhases};

const SHORTEST_NOTICEABLE_SLOWDOWN: Duration = Duration::from_secs(1);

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
        slower_boot: SeverityLimits<Percentage>,
    ) -> Option<Self> {
        let previous_time = Time::try_from(previous)
            .inspect_err(|conversion_failure| {
                tracing::warn!(?previous, error = ?conversion_failure, "startup slowdown: previous duration not convertible");
            })
            .ok()?;
        let current_time = Time::try_from(current)
            .inspect_err(|conversion_failure| {
                tracing::warn!(?current, error = ?conversion_failure, "startup slowdown: current duration not convertible");
            })
            .ok()?;
        let change: Ratio = current_time / previous_time;
        let change = Some(change - Ratio::new::<ratio>(1.0)).filter(|change| change.is_finite())?;
        Some(Self {
            previous,
            change,
            severity: current
                .checked_sub(previous)
                .filter(|slowdown| *slowdown >= SHORTEST_NOTICEABLE_SLOWDOWN)
                .map_or(Severity::Normal, |_slowdown| {
                    Crossing::AtOrAbove.severity(&change, &slower_boot.converted())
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
        slower_boot: SeverityLimits<Percentage>,
    ) -> Option<Self> {
        let stages = [BootStage::Kernel, BootStage::Initrd, BootStage::Userspace]
            .into_iter()
            .filter_map(|stage| {
                Some(StageComparison {
                    stage,
                    comparison: DurationComparison::compared_durations(
                        current.stage_duration(stage)?,
                        previous.stage_duration(stage)?,
                        slower_boot,
                    )?,
                })
            })
            .collect();
        Some(Self {
            os_startup: DurationComparison::compared_durations(
                current.total(),
                previous.total(),
                slower_boot,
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
