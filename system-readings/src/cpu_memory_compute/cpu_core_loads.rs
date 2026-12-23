use std::{thread, time::Duration};

use futures::Stream;
use procfs::{CpuInfo, CpuTime, Current, CurrentSI, KernelStats};
use uom::si::{f64::Ratio, ratio::ratio};

use super::{
    cpu_core_deep_idle::{CoreDeepIdle, IdleSnapshot},
    cpu_topology::CpuTopology,
};
use crate::{
    PolledSource, ReadCadence, Source,
    blocking_background_work::{PreparedOnce, blocking_poll, blocking_poll_carrying},
    source_loops::poll_loop,
    system_protocol_clients::sysfs_attribute_reads::{
        CpuTickCounter, FileReadError, KernelReportError,
    },
};

const CPU_USAGE_POLLING: Duration = Duration::from_secs(3);

const SAMPLE_GAP: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoreLoad {
    pub core: u32,
    pub busy: Ratio,
    pub split: LoadSplit,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CpuUsage {
    pub busy: Ratio,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CpuCoreLoads {
    pub cores: Vec<CoreLoad>,
    pub deep_idle: Vec<CoreDeepIdle>,
    pub topology: CpuTopology,
}

#[derive(Debug, Clone, Hash)]
pub struct CpuUsageSource;

impl Source for CpuUsageSource {
    type Value = CpuUsage;
    type SourceError = FileReadError;

    const NAME: &'static str = "CPU load";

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

impl PolledSource for CpuUsageSource {
    const POLL_PERIOD: Duration = CPU_USAGE_POLLING;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<CpuUsage, Self::SourceError> {
        blocking_poll(read_cpu_usage).await
    }
}

#[derive(Debug, Clone, Hash)]
pub struct CpuCoreLoadsSource;

impl Source for CpuCoreLoadsSource {
    type Value = CpuCoreLoads;
    type SourceError = FileReadError;

    const NAME: &'static str = "CPU load per chiplet";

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

impl PolledSource for CpuCoreLoadsSource {
    const POLL_PERIOD: Duration = CPU_USAGE_POLLING;

    type PollState = PreparedOnce<CpuTopology>;

    async fn poll(
        &self,
        topology: &mut PreparedOnce<CpuTopology>,
    ) -> Result<CpuCoreLoads, Self::SourceError> {
        blocking_poll_carrying(topology, |topology| {
            read_core_loads(topology.prepared_with(CpuTopology::detect).clone())
        })
        .await
    }
}

fn read_cpu_usage() -> Result<CpuUsage, FileReadError> {
    let sample = CpuStatSample::take()?;
    Ok(CpuUsage {
        busy: sample
            .busy_fraction()
            .ok_or(KernelReportError::CpuTicksStalled)?,
    })
}

fn read_core_loads(topology: CpuTopology) -> Result<CpuCoreLoads, FileReadError> {
    let earlier_idle = IdleSnapshot::read();
    let sample = CpuStatSample::take()?;
    let later_idle = IdleSnapshot::read();
    Ok(CpuCoreLoads {
        cores: sample.core_loads(),
        deep_idle: later_idle.deep_idle_since(&earlier_idle),
        topology,
    })
}

#[must_use]
pub fn cpu_busy_frac() -> Option<f64> {
    let sample = CpuStatSample::take()
        .inspect_err(|sample_failure| tracing::warn!(error = %sample_failure, "cpu load"))
        .ok()?;
    Some(sample.busy_fraction()?.get::<ratio>())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoadSplit {
    pub user: Ratio,
    pub system: Ratio,
    pub iowait: Ratio,
    pub irq: Ratio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Jiffies {
    user: u64,
    system: u64,
    idle: u64,
    iowait: u64,
    irq: u64,
    total: u64,
}

impl TryFrom<&CpuTime> for Jiffies {
    type Error = KernelReportError;

    fn try_from(cpu_time: &CpuTime) -> Result<Self, KernelReportError> {
        let reported = |ticks: Option<u64>, counter: CpuTickCounter| {
            ticks.ok_or(KernelReportError::CpuTicksMissing(counter))
        };
        let iowait = reported(cpu_time.iowait, CpuTickCounter::Iowait)?;
        let irq = reported(cpu_time.irq, CpuTickCounter::Irq)?;
        let softirq = reported(cpu_time.softirq, CpuTickCounter::Softirq)?;
        let steal = reported(cpu_time.steal, CpuTickCounter::Steal)?;
        let guest = reported(cpu_time.guest, CpuTickCounter::Guest)?;
        let guest_nice = reported(cpu_time.guest_nice, CpuTickCounter::GuestNice)?;
        Ok(Jiffies {
            user: cpu_time.user + cpu_time.nice,
            system: cpu_time.system,
            idle: cpu_time.idle,
            iowait,
            irq: irq + softirq,
            total: [
                cpu_time.user,
                cpu_time.nice,
                cpu_time.system,
                cpu_time.idle,
                iowait,
                irq,
                softirq,
                steal,
                guest,
                guest_nice,
            ]
            .iter()
            .sum(),
        })
    }
}

impl Jiffies {
    fn elapsed_since(&self, earlier: &Jiffies) -> Option<Jiffies> {
        let elapsed = Jiffies {
            user: self.user.checked_sub(earlier.user)?,
            system: self.system.checked_sub(earlier.system)?,
            idle: self.idle.checked_sub(earlier.idle)?,
            iowait: self.iowait.checked_sub(earlier.iowait)?,
            irq: self.irq.checked_sub(earlier.irq)?,
            total: self.total.checked_sub(earlier.total)?,
        };
        (elapsed.total > 0).then_some(elapsed)
    }

    fn share(&self, part: u64) -> Ratio {
        Ratio::new::<ratio>((part as f64 / self.total as f64).clamp(0.0, 1.0))
    }

    fn busy(&self) -> Ratio {
        self.share(
            self.total
                .checked_sub(self.idle)
                .expect("idle ticks are part of all ticks"),
        )
    }

    fn split(&self) -> LoadSplit {
        LoadSplit {
            user: self.share(self.user),
            system: self.share(self.system),
            iowait: self.share(self.iowait),
            irq: self.share(self.irq),
        }
    }

    fn busy_fraction_since(&self, earlier: &Jiffies) -> Option<Ratio> {
        Some(self.elapsed_since(earlier)?.busy())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CoreJiffies {
    core: u32,
    jiffies: Jiffies,
}

impl CoreJiffies {
    fn load_since(&self, earlier: &CpuStat) -> Option<CoreLoad> {
        let before = earlier
            .cores
            .iter()
            .find(|earlier_core| earlier_core.core == self.core)?;
        let elapsed = self.jiffies.elapsed_since(&before.jiffies)?;
        Some(CoreLoad {
            core: self.core,
            busy: elapsed.busy(),
            split: elapsed.split(),
        })
    }
}

fn online_cores() -> Result<Vec<u32>, FileReadError> {
    let cpuinfo = CpuInfo::current()?;
    (0..cpuinfo.num_cores())
        .map(|position| {
            let processor_text = cpuinfo
                .get_field(position, "processor")
                .ok_or(KernelReportError::ProcessorNumberMissing)?;
            Ok(processor_text
                .parse()
                .map_err(KernelReportError::ProcessorNumberInvalid)?)
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CpuStat {
    overall: Jiffies,
    cores: Vec<CoreJiffies>,
}

impl CpuStat {
    fn read(online_cores: &[u32]) -> Result<Self, FileReadError> {
        let kernel_stats = KernelStats::current()?;
        if kernel_stats.cpu_time.len() != online_cores.len() {
            return Err(KernelReportError::OnlineCpusDiffer {
                stat_cpus: kernel_stats.cpu_time.len(),
                cpuinfo_cpus: online_cores.len(),
            }
            .into());
        }
        Ok(CpuStat {
            overall: Jiffies::try_from(&kernel_stats.total)?,
            cores: online_cores
                .iter()
                .zip(&kernel_stats.cpu_time)
                .map(|(core, cpu_time)| {
                    Ok(CoreJiffies {
                        core: *core,
                        jiffies: Jiffies::try_from(cpu_time)?,
                    })
                })
                .collect::<Result<_, FileReadError>>()?,
        })
    }
}

struct CpuStatSample {
    earlier: CpuStat,
    later: CpuStat,
}

impl CpuStatSample {
    fn take() -> Result<Self, FileReadError> {
        let online_cores = online_cores()?;
        let earlier = CpuStat::read(&online_cores)?;
        thread::sleep(SAMPLE_GAP);
        let later = CpuStat::read(&online_cores)?;
        Ok(CpuStatSample { earlier, later })
    }

    fn busy_fraction(&self) -> Option<Ratio> {
        self.later
            .overall
            .busy_fraction_since(&self.earlier.overall)
    }

    fn core_loads(&self) -> Vec<CoreLoad> {
        self.later
            .cores
            .iter()
            .filter_map(|core| core.load_since(&self.earlier))
            .collect()
    }
}
