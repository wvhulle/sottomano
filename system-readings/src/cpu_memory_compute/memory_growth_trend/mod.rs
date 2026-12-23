use std::{
    collections::HashMap,
    mem::take,
    time::{Duration, Instant},
};

use bytesize::ByteSize;
use futures::Stream;
use procfs::{
    Current, Meminfo, WithCurrentSystemInfo,
    process::{Process, all_processes},
};
use sottomano_system_ids::ProcessId;
use sottomano_toml_config::{
    panel_menus::hardware_menu::memory_growth_trend::MemoryGrowthTrendConfig,
    severity::{Crossing, Severity, SeverityLimits},
};
use uom::si::{
    f64::{Information, InformationRate, Time},
    information::byte,
    information_rate::byte_per_second,
    time::second,
};

use crate::{
    PolledSource, ReadCadence, Source,
    blocking_background_work::{PreparedOnce, blocking_poll_carrying},
    cpu_memory_compute::cpu_busy_processes::ProcessIncarnation,
    desktop_windows_apps::process_tree_inspection::binary_name,
    source_loops::poll_loop,
    system_protocol_clients::sysfs_attribute_reads::{FileReadError, KernelReportError},
};

const SHOWN_CHANGING_PROCESSES: usize = 3;
const GROWTH_POLL_PERIOD: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq)]
pub struct MemoryGrowth {
    pub trend: MemoryUsageTrend,
    pub filling_limits: SeverityLimits<Duration>,
    pub changing_processes: Vec<ChangingMemoryProcess>,
}

impl MemoryGrowth {
    #[must_use]
    pub fn filling_severity(&self) -> Severity {
        match self.trend {
            MemoryUsageTrend::Measured {
                exhaustion: ExhaustionProjection::FullWithin(remaining),
                ..
            } => Crossing::Below.severity(&remaining, &self.filling_limits),
            MemoryUsageTrend::Measuring | MemoryUsageTrend::Measured { .. } => Severity::Normal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MemoryUsageTrend {
    Measuring,
    Measured {
        used_rate: InformationRate,
        exhaustion: ExhaustionProjection,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExhaustionProjection {
    BeyondProjection,
    FullWithin(Duration),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChangingMemoryProcess {
    pub pid: ProcessId,
    pub name: String,
    pub resident: ByteSize,
    pub change_rate: InformationRate,
}

#[derive(Debug, Clone, Hash)]
pub struct MemoryGrowthSource {
    pub trend_config: MemoryGrowthTrendConfig,
}

impl Source for MemoryGrowthSource {
    type Value = MemoryGrowth;
    type SourceError = FileReadError;

    const NAME: &'static str = "RAM growth";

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

impl PolledSource for MemoryGrowthSource {
    const POLL_PERIOD: Duration = GROWTH_POLL_PERIOD;

    type PollState = PreparedOnce<SmoothedMemoryTrend>;

    async fn poll(
        &self,
        trend_state: &mut PreparedOnce<SmoothedMemoryTrend>,
    ) -> Result<MemoryGrowth, Self::SourceError> {
        let trend_config = self.trend_config.clone();
        blocking_poll_carrying(trend_state, move |trend_state| {
            read_memory_growth(trend_state, &trend_config, Instant::now())
        })
        .await
    }
}

fn read_memory_growth(
    trend_state: &mut PreparedOnce<SmoothedMemoryTrend>,
    trend_config: &MemoryGrowthTrendConfig,
    now: Instant,
) -> Result<MemoryGrowth, FileReadError> {
    let usage = read_used_and_headroom()?;
    let residents = resident_by_process()?;
    let filling_limits = SeverityLimits::from(trend_config);
    let PreparedOnce::Prepared(smoothed_trend) = trend_state else {
        *trend_state = PreparedOnce::Prepared(SmoothedMemoryTrend::started(
            trend_config.trend_window,
            now,
            usage.used,
            &residents,
        ));
        return Ok(MemoryGrowth {
            trend: MemoryUsageTrend::Measuring,
            filling_limits,
            changing_processes: Vec::new(),
        });
    };
    let changing_processes = smoothed_trend
        .advanced(now, usage.used, residents)
        .into_iter()
        .map(with_binary_name)
        .collect();
    Ok(MemoryGrowth {
        trend: measured_usage_trend(smoothed_trend.used.rate(), usage.headroom),
        filling_limits,
        changing_processes,
    })
}

fn measured_usage_trend(used_rate: InformationRate, headroom: ByteSize) -> MemoryUsageTrend {
    MemoryUsageTrend::Measured {
        used_rate,
        exhaustion: projected_exhaustion(headroom, used_rate),
    }
}

struct UsedAndHeadroom {
    used: ByteSize,
    headroom: ByteSize,
}

fn read_used_and_headroom() -> Result<UsedAndHeadroom, FileReadError> {
    let info = Meminfo::current()?;
    let available = info
        .mem_available
        .ok_or(KernelReportError::MemAvailableMissing)?;
    let used = info
        .mem_total
        .checked_sub(available)
        .ok_or(KernelReportError::AvailableAboveTotal)?;
    Ok(UsedAndHeadroom {
        used: ByteSize::b(used),
        headroom: ByteSize::b(
            available
                .checked_add(info.swap_free)
                .expect("available memory and free swap together fit u64 bytes"),
        ),
    })
}

fn projected_exhaustion(headroom: ByteSize, used_rate: InformationRate) -> ExhaustionProjection {
    if used_rate <= InformationRate::new::<byte_per_second>(0.0) {
        return ExhaustionProjection::BeyondProjection;
    }
    let until_full = Information::new::<byte>(headroom.as_u64() as f64) / used_rate;
    match Duration::try_from_secs_f64(until_full.get::<second>()) {
        Ok(remaining) => ExhaustionProjection::FullWithin(remaining),
        Err(conversion_failure) => {
            tracing::debug!(%headroom, bytes_per_second = used_rate.get::<byte_per_second>(), error = %conversion_failure, "memory growth: no exhaustion projection");
            ExhaustionProjection::BeyondProjection
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProcessResident {
    incarnation: ProcessIncarnation,
    command_name: String,
    resident: ByteSize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct SmoothedGrowth {
    sampled: ByteSize,
    weighted_rate: InformationRate,
    weight: f64,
}

impl SmoothedGrowth {
    fn first_sample(sampled: ByteSize) -> Self {
        Self {
            sampled,
            weighted_rate: InformationRate::new::<byte_per_second>(0.0),
            weight: 0.0,
        }
    }

    fn advanced(self, sampled: ByteSize, elapsed: Duration, trend_window: Duration) -> Self {
        let change =
            Information::new::<byte>(sampled.as_u64() as f64 - self.sampled.as_u64() as f64);
        let interval_rate: InformationRate =
            (change / Time::new::<second>(elapsed.as_secs_f64())).into();
        let decay = (-elapsed.as_secs_f64() / trend_window.as_secs_f64()).exp();
        Self {
            sampled,
            weighted_rate: self.weighted_rate * decay + interval_rate * (1.0 - decay),
            weight: self.weight * decay + (1.0 - decay),
        }
    }

    fn rate(self) -> InformationRate {
        self.weighted_rate / self.weight
    }
}

#[derive(Debug)]
pub struct SmoothedMemoryTrend {
    trend_window: Duration,
    polled_at: Instant,
    used: SmoothedGrowth,
    residents: HashMap<ProcessIncarnation, SmoothedGrowth>,
}

impl SmoothedMemoryTrend {
    fn started(
        trend_window: Duration,
        now: Instant,
        used: ByteSize,
        residents: &[ProcessResident],
    ) -> Self {
        Self {
            trend_window,
            polled_at: now,
            used: SmoothedGrowth::first_sample(used),
            residents: residents
                .iter()
                .map(|sample| {
                    (
                        sample.incarnation,
                        SmoothedGrowth::first_sample(sample.resident),
                    )
                })
                .collect(),
        }
    }

    fn advanced(
        &mut self,
        now: Instant,
        used: ByteSize,
        residents: Vec<ProcessResident>,
    ) -> Vec<ChangingMemoryProcess> {
        let elapsed = now
            .checked_duration_since(self.polled_at)
            .expect("memory polls are taken in order");
        let trend_window = self.trend_window;
        self.polled_at = now;
        self.used = self.used.advanced(used, elapsed, trend_window);
        let mut earlier_residents = take(&mut self.residents);
        self.residents = residents
            .iter()
            .map(|sample| {
                let smoothed = earlier_residents.remove(&sample.incarnation).map_or_else(
                    || SmoothedGrowth::first_sample(sample.resident),
                    |earlier| earlier.advanced(sample.resident, elapsed, trend_window),
                );
                (sample.incarnation, smoothed)
            })
            .collect();
        let mut changing: Vec<ChangingMemoryProcess> = residents
            .into_iter()
            .filter_map(|sample| {
                let smoothed = self.residents[&sample.incarnation];
                (smoothed.weight > 0.0 && smoothed.weighted_rate.get::<byte_per_second>() != 0.0)
                    .then(|| ChangingMemoryProcess {
                        pid: sample.incarnation.pid,
                        name: sample.command_name,
                        resident: sample.resident,
                        change_rate: smoothed.rate(),
                    })
            })
            .collect();
        changing.sort_by(|faster, slower| {
            slower
                .change_rate
                .get::<byte_per_second>()
                .abs()
                .total_cmp(&faster.change_rate.get::<byte_per_second>().abs())
        });
        changing.truncate(SHOWN_CHANGING_PROCESSES);
        changing
    }
}

fn with_binary_name(process: ChangingMemoryProcess) -> ChangingMemoryProcess {
    let name = Process::try_from(process.pid)
        .inspect_err(|open_failure| {
            tracing::debug!(pid = %process.pid, error = %open_failure, "memory growth: cannot open process");
        })
        .ok()
        .and_then(|handle| binary_name(&handle))
        .unwrap_or(process.name);
    ChangingMemoryProcess { name, ..process }
}

fn resident_by_process() -> Result<Vec<ProcessResident>, FileReadError> {
    Ok(all_processes()?
        .filter_map(|process_entry| {
            process_entry
                .inspect_err(|listing_failure| {
                    tracing::debug!(error = %listing_failure, "memory growth: skipping unlistable process");
                })
                .ok()
        })
        .filter_map(|process| {
            let stat = process
                .stat()
                .inspect_err(|stat_failure| {
                    tracing::debug!(process = process.pid(), error = %stat_failure, "memory growth: cannot read stat of process");
                })
                .ok()?;
            Some(ProcessResident {
                incarnation: ProcessIncarnation {
                    pid: ProcessId::from(&stat),
                    started: stat.starttime,
                },
                resident: ByteSize::b(stat.rss_bytes().get()),
                command_name: stat.comm,
            })
        })
        .collect())
}

#[cfg(test)]
mod memory_growth_trend_tests;
