use std::time::Duration;

use futures::{Stream, stream};
use tokio::task::spawn_blocking;
use uom::si::f64::Frequency;

use super::{
    core_freqs,
    cpu_topology::CpuTopology,
    intel_thermal_throttle_counters::{ThermalThrottleActivity, ThrottleBaseline},
    kernel_frequency_limit_causes::{CoreLimitCauses, FrequencyLimitCause, core_limit_causes},
};
use crate::{
    PolledSource, ReadCadence, Source,
    blocking_background_work::{PreparedOnce, blocking_poll_carrying},
    source_loops::poll_loop,
    system_protocol_clients::sysfs_attribute_reads::{FileReadError, KernelReportError},
};

const CPU_CLOCK_POLLING: Duration = CLOCK_POLLING_PERIOD;

const CLOCK_POLLING_PERIOD: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrequencyBand {
    pub floor: Frequency,
    pub policy_ceiling: Frequency,
    pub hardware_ceiling: Frequency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockLimitKind {
    Thermal,
    NonThermal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyRestriction {
    Capped,
    Unrestricted,
}

impl FrequencyBand {
    #[must_use]
    pub fn policy_restriction(self) -> PolicyRestriction {
        if self.policy_ceiling < self.hardware_ceiling {
            PolicyRestriction::Capped
        } else {
            PolicyRestriction::Unrestricted
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoreFreq {
    pub core: u32,
    pub frequency: Frequency,
    pub band: FrequencyBand,
    pub preference_rank: PreferredCoreRank,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreferredCoreRank {
    NotRanked,
    Ranked(u32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct CpuClock {
    pub cores: Vec<CoreFreq>,
    pub limit_causes: Vec<CoreLimitCauses>,
    pub thermal_throttle_activity: ThermalThrottleActivity,
    pub topology: CpuTopology,
}

#[derive(Debug)]
pub struct ClockProbe {
    topology: CpuTopology,
    throttle_baseline: ThrottleBaseline,
}

impl CpuClock {
    fn frequencies(&self) -> impl Iterator<Item = Frequency> + '_ {
        self.cores.iter().map(|core| core.frequency)
    }

    #[must_use]
    pub fn average(&self) -> Option<Frequency> {
        let count = self.cores.len();
        (count > 0).then(|| self.frequencies().sum::<Frequency>() / count as f64)
    }

    #[must_use]
    pub fn limited_cores(&self) -> usize {
        self.limit_causes
            .iter()
            .filter(|core| !core.causes.is_empty())
            .count()
    }

    #[must_use]
    pub fn limit_kind(&self) -> ClockLimitKind {
        if self
            .limit_causes
            .iter()
            .flat_map(|core| &core.causes)
            .any(|cause| matches!(cause, FrequencyLimitCause::KernelThermalCooling { .. }))
        {
            ClockLimitKind::Thermal
        } else {
            ClockLimitKind::NonThermal
        }
    }

    pub fn lowest(&self) -> Option<Frequency> {
        self.frequencies().reduce(Frequency::min)
    }

    pub fn highest(&self) -> Option<Frequency> {
        self.frequencies().reduce(Frequency::max)
    }

    #[must_use]
    pub fn shared_ceiling(&self) -> Option<Frequency> {
        self.shared(|band| band.policy_ceiling)
    }

    #[must_use]
    pub fn shared_floor(&self) -> Option<Frequency> {
        self.shared(|band| band.floor)
    }

    #[must_use]
    pub fn shared_hardware_ceiling(&self) -> Option<Frequency> {
        self.shared(|band| band.hardware_ceiling)
    }

    #[must_use]
    pub fn shared_causes(&self) -> Vec<FrequencyLimitCause> {
        let Some((first, rest)) = self.limit_causes.split_first() else {
            return Vec::new();
        };
        first
            .causes
            .iter()
            .copied()
            .filter(|cause| rest.iter().all(|core| core.causes.contains(cause)))
            .collect()
    }

    fn shared(&self, edge: fn(FrequencyBand) -> Frequency) -> Option<Frequency> {
        let first = edge(self.cores.first()?.band);
        self.cores
            .iter()
            .all(|core| edge(core.band) == first)
            .then_some(first)
    }
}

#[derive(Debug, Clone, Hash)]
pub struct CpuClockSource;

impl Source for CpuClockSource {
    type Value = CpuClock;
    type SourceError = FileReadError;

    const NAME: &'static str = "CPU clock";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        stream::once(async {
            match spawn_blocking(core_freqs).await {
                Ok(cores) if !cores.is_empty() => Ok(()),
                Ok(_) | Err(_) => Err(FileReadError::Missing("CPU frequency scaling")),
            }
        })
    }

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        poll_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Polled {
            period: Self::POLL_PERIOD,
        }
    }
}

impl PolledSource for CpuClockSource {
    const POLL_PERIOD: Duration = CPU_CLOCK_POLLING;

    type PollState = PreparedOnce<ClockProbe>;

    async fn poll(
        &self,
        clock_probe: &mut PreparedOnce<ClockProbe>,
    ) -> Result<CpuClock, Self::SourceError> {
        blocking_poll_carrying(clock_probe, |clock_probe| {
            read_cpu_clock(clock_probe.prepared_with(|| ClockProbe {
                topology: CpuTopology::detect(),
                throttle_baseline: ThrottleBaseline::default(),
            }))
        })
        .await
    }
}

fn read_cpu_clock(probe: &mut ClockProbe) -> Result<CpuClock, FileReadError> {
    let cores = core_freqs();
    if cores.is_empty() {
        return Err(KernelReportError::CpuFrequenciesAbsent.into());
    }
    Ok(CpuClock {
        limit_causes: core_limit_causes(&cores),
        thermal_throttle_activity: probe
            .throttle_baseline
            .activity_over_window(cores.iter().map(|core| core.core)),
        cores,
        topology: probe.topology.clone(),
    })
}
