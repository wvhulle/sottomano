use std::{
    collections::{HashMap, VecDeque},
    time::{Duration, Instant},
};

use bytesize::ByteSize;
use procfs::{
    Current, Meminfo, WithCurrentSystemInfo,
    process::{Process, all_processes},
};
use sottomano_ctl::system_ids::ProcessId;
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
    PolledSource, Source,
    blocking_background_work::{PreparedOnce, blocking_poll_carrying},
    cpu_memory_compute::{
        cpu_busy_processes::ProcessIncarnation,
        memory_usage::{MEMINFO, PROC},
    },
    desktop_windows_apps::process_tree_inspection::binary_name,
    system_protocol_clients::sysfs_attribute_reads::FileReadError,
};

const MEMORY_GROWTH_POLLING: Duration = GROWTH_POLL_PERIOD;

const SHOWN_GROWING_PROCESSES: usize = 3;
const GROWTH_POLL_PERIOD: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq)]
pub struct MemoryGrowth {
    pub trend: MemoryUsageTrend,
    pub filling_limits: SeverityLimits<Duration>,
    pub growing_processes: Vec<GrowingMemoryProcess>,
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
pub struct GrowingMemoryProcess {
    pub pid: ProcessId,
    pub name: String,
    pub resident: ByteSize,
    pub growth_rate: InformationRate,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrowingProcesses {
    pub processes: Vec<GrowingMemoryProcess>,
}

impl From<&MemoryGrowth> for GrowingProcesses {
    fn from(growth: &MemoryGrowth) -> Self {
        GrowingProcesses {
            processes: growth.growing_processes.clone(),
        }
    }
}

impl Source for MemoryGrowth {
    type SourceError = FileReadError;
    type SourceInputs = MemoryGrowthTrendConfig;

    const NAME: &'static str = "RAM growth";
}

impl PolledSource for MemoryGrowth {
    const POLL_PERIOD: Duration = MEMORY_GROWTH_POLLING;

    type PollState = PreparedOnce<MemoryTrendWindow>;

    async fn poll(
        trend_config: &Self::SourceInputs,
        trend_window: &mut PreparedOnce<MemoryTrendWindow>,
    ) -> Result<Self, Self::SourceError> {
        let trend_config = trend_config.clone();
        blocking_poll_carrying(trend_window, move |trend_window| {
            read_memory_growth(
                trend_window
                    .prepared_with(|| MemoryTrendWindow::spanning(trend_config.trend_window)),
                &trend_config,
                Instant::now(),
            )
        })
        .await
    }
}

fn read_memory_growth(
    window: &mut MemoryTrendWindow,
    trend_config: &MemoryGrowthTrendConfig,
    now: Instant,
) -> Result<MemoryGrowth, FileReadError> {
    let usage = read_used_and_headroom()?;
    let trend = window
        .record_used(now, usage.used)
        .map_or(MemoryUsageTrend::Measuring, |used_rate| {
            measured_usage_trend(used_rate, usage.headroom)
        });
    let growing_processes = window
        .record_residents(now, resident_by_process()?)
        .into_iter()
        .map(with_binary_name)
        .collect();
    Ok(MemoryGrowth {
        trend,
        filling_limits: SeverityLimits::from(trend_config),
        growing_processes,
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
    let info = Meminfo::current().map_err(|_| FileReadError::Unreadable(MEMINFO.to_owned()))?;
    let available = info
        .mem_available
        .ok_or_else(|| FileReadError::Unparsable(format!("{MEMINFO} field MemAvailable")))?;
    let used = info.mem_total.checked_sub(available).ok_or_else(|| {
        FileReadError::Unparsable(format!("{MEMINFO} MemAvailable above MemTotal"))
    })?;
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
            tracing::debug!(
                "memory growth: no exhaustion projection for {headroom} headroom at {} bytes per \
                 second: {conversion_failure}",
                used_rate.get::<byte_per_second>()
            );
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

#[derive(Debug)]
pub struct MemoryTrendWindow {
    window_length: Duration,
    used_samples: VecDeque<(Instant, ByteSize)>,
    resident_snapshots: VecDeque<(Instant, HashMap<ProcessIncarnation, ByteSize>)>,
}

impl MemoryTrendWindow {
    fn spanning(window_length: Duration) -> Self {
        Self {
            window_length,
            used_samples: VecDeque::new(),
            resident_snapshots: VecDeque::new(),
        }
    }

    fn record_used(&mut self, now: Instant, used: ByteSize) -> Option<InformationRate> {
        self.used_samples.push_back((now, used));
        drop_samples_outside_window(&mut self.used_samples, self.window_length, now);
        used_growth_rate(&self.used_samples, self.window_length / 2)
    }

    fn record_residents(
        &mut self,
        now: Instant,
        residents: Vec<ProcessResident>,
    ) -> Vec<GrowingMemoryProcess> {
        drop_samples_outside_window(&mut self.resident_snapshots, self.window_length, now);
        let growing = self
            .resident_snapshots
            .front()
            .map(|(baseline_at, baseline)| {
                fastest_growing_processes(
                    &residents,
                    baseline,
                    now.checked_duration_since(*baseline_at)
                        .expect("the resident baseline was sampled before now"),
                )
            })
            .unwrap_or_default();
        self.resident_snapshots.push_back((
            now,
            residents
                .into_iter()
                .map(|sample| (sample.incarnation, sample.resident))
                .collect(),
        ));
        growing
    }
}

fn drop_samples_outside_window<Sample>(
    samples: &mut VecDeque<(Instant, Sample)>,
    window_length: Duration,
    now: Instant,
) {
    while samples.front().is_some_and(|(sampled_at, _)| {
        now.checked_duration_since(*sampled_at)
            .expect("memory samples are taken before now")
            > window_length
    }) {
        samples.pop_front();
    }
}

fn used_growth_rate(
    samples: &VecDeque<(Instant, ByteSize)>,
    minimum_span: Duration,
) -> Option<InformationRate> {
    let (first_at, _) = *samples.front()?;
    let (last_at, _) = *samples.back()?;
    if last_at
        .checked_duration_since(first_at)
        .expect("memory samples are queued in sampling order")
        < minimum_span
    {
        return None;
    }
    let points: Vec<(f64, f64)> = samples
        .iter()
        .map(|(sampled_at, used)| {
            (
                sampled_at
                    .checked_duration_since(first_at)
                    .expect("memory samples are queued in sampling order")
                    .as_secs_f64(),
                used.as_u64() as f64,
            )
        })
        .collect();
    let point_count = points.len() as f64;
    let mean_seconds = points.iter().map(|(seconds, _)| seconds).sum::<f64>() / point_count;
    let mean_bytes = points.iter().map(|(_, bytes)| bytes).sum::<f64>() / point_count;
    let covariance: f64 = points
        .iter()
        .map(|(seconds, bytes)| (seconds - mean_seconds) * (bytes - mean_bytes))
        .sum();
    let variance: f64 = points
        .iter()
        .map(|(seconds, _)| (seconds - mean_seconds).powi(2))
        .sum();
    (variance > 0.0).then(|| InformationRate::new::<byte_per_second>(covariance / variance))
}

fn fastest_growing_processes(
    residents: &[ProcessResident],
    baseline: &HashMap<ProcessIncarnation, ByteSize>,
    elapsed: Duration,
) -> Vec<GrowingMemoryProcess> {
    if elapsed.is_zero() {
        return Vec::new();
    }
    let elapsed_time = Time::new::<second>(elapsed.as_secs_f64());
    let mut growing: Vec<GrowingMemoryProcess> = residents
        .iter()
        .filter_map(|sample| {
            let earlier = *baseline.get(&sample.incarnation)?;
            (sample.resident > earlier).then(|| GrowingMemoryProcess {
                pid: sample.incarnation.pid,
                name: sample.command_name.clone(),
                resident: sample.resident,
                growth_rate: (Information::new::<byte>((sample.resident - earlier).as_u64() as f64)
                    / elapsed_time)
                    .into(),
            })
        })
        .collect();
    growing.sort_by(|faster, slower| {
        slower
            .growth_rate
            .get::<byte_per_second>()
            .total_cmp(&faster.growth_rate.get::<byte_per_second>())
    });
    growing.truncate(SHOWN_GROWING_PROCESSES);
    growing
}

fn with_binary_name(process: GrowingMemoryProcess) -> GrowingMemoryProcess {
    let name = Process::try_from(process.pid)
        .inspect_err(|open_failure| {
            tracing::debug!(
                "memory growth: cannot open process {}: {open_failure}",
                process.pid
            );
        })
        .ok()
        .and_then(|handle| binary_name(&handle))
        .unwrap_or(process.name);
    GrowingMemoryProcess { name, ..process }
}

fn resident_by_process() -> Result<Vec<ProcessResident>, FileReadError> {
    Ok(all_processes()
        .map_err(|_| FileReadError::Unreadable(PROC.to_owned()))?
        .filter_map(|process_entry| {
            process_entry
                .inspect_err(|listing_failure| {
                    tracing::debug!(
                        "memory growth: skipping unlistable process: {listing_failure}"
                    );
                })
                .ok()
        })
        .filter_map(|process| {
            let stat = process
                .stat()
                .inspect_err(|stat_failure| {
                    tracing::debug!(
                        "memory growth: cannot read stat of process {}: {stat_failure}",
                        process.pid()
                    );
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
