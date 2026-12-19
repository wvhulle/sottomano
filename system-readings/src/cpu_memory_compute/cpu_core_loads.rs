use std::{fs, thread, time::Duration};

use uom::si::{f64::Ratio, ratio::ratio};

use super::{
    cpu_core_deep_idle::{CoreDeepIdle, IdleSnapshot},
    cpu_core_index,
    cpu_topology::CpuTopology,
};
use crate::{
    PolledSource, Source,
    blocking_background_work::{PreparedOnce, blocking_poll, blocking_poll_carrying},
    system_protocol_clients::sysfs_attribute_reads::FileReadError,
};

const CPU_USAGE_POLLING: Duration = Duration::from_secs(3);

const CPU_STAT: &str = "/proc/stat";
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

impl Source for CpuUsage {
    type SourceError = FileReadError;
    type SourceInputs = ();

    const NAME: &'static str = "CPU load";
}

impl PolledSource for CpuUsage {
    const POLL_PERIOD: Duration = CPU_USAGE_POLLING;

    type PollState = ();

    async fn poll(
        (): &Self::SourceInputs,
        _poll_state: &mut (),
    ) -> Result<Self, Self::SourceError> {
        blocking_poll(read_cpu_usage).await
    }
}

impl Source for CpuCoreLoads {
    type SourceError = FileReadError;
    type SourceInputs = ();

    const NAME: &'static str = "CPU load per chiplet";
}

impl PolledSource for CpuCoreLoads {
    const POLL_PERIOD: Duration = CPU_USAGE_POLLING;

    type PollState = PreparedOnce<CpuTopology>;

    async fn poll(
        (): &Self::SourceInputs,
        topology: &mut PreparedOnce<CpuTopology>,
    ) -> Result<Self, Self::SourceError> {
        blocking_poll_carrying(topology, |topology| {
            read_core_loads(topology.prepared_with(CpuTopology::detect).clone())
        })
        .await
    }
}

fn unreadable() -> FileReadError {
    FileReadError::Unreadable(CPU_STAT.to_owned())
}

fn read_cpu_usage() -> Result<CpuUsage, FileReadError> {
    let sample = CpuStatSample::take()?;
    Ok(CpuUsage {
        busy: sample.busy_fraction().ok_or_else(unreadable)?,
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
    user: i64,
    system: i64,
    idle: i64,
    iowait: i64,
    irq: i64,
    total: i64,
}

impl Jiffies {
    fn parsed_counters<'stat_line>(
        counters: impl Iterator<Item = &'stat_line str>,
    ) -> Option<Self> {
        let counters: Vec<i64> = counters
            .map(str::parse)
            .collect::<Result<_, _>>()
            .inspect_err(|parse_failure| {
                tracing::warn!(%CPU_STAT, error = %parse_failure, "cpu load: invalid jiffies counter");
            })
            .ok()?;
        let counter = |position: usize| counters.get(position).copied();
        Some(Jiffies {
            user: counter(0)? + counter(1)?,
            system: counter(2)?,
            idle: counter(3)?,
            iowait: counter(4)?,
            irq: counter(5)? + counter(6)?,
            total: counters.iter().sum(),
        })
    }

    fn elapsed_since(&self, earlier: &Jiffies) -> Option<Jiffies> {
        let elapsed = Jiffies {
            user: self.user - earlier.user,
            system: self.system - earlier.system,
            idle: self.idle - earlier.idle,
            iowait: self.iowait - earlier.iowait,
            irq: self.irq - earlier.irq,
            total: self.total - earlier.total,
        };
        (elapsed.total > 0).then_some(elapsed)
    }

    fn share(&self, part: i64) -> Ratio {
        Ratio::new::<ratio>((part as f64 / self.total as f64).clamp(0.0, 1.0))
    }

    fn busy(&self) -> Ratio {
        self.share(self.total - self.idle)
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
    fn parse(line: &str) -> Option<Self> {
        let mut tokens = line.split_whitespace();
        let core = cpu_core_index(tokens.next()?)?;
        Some(CoreJiffies {
            core,
            jiffies: Jiffies::parsed_counters(tokens)?,
        })
    }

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

#[derive(Debug, Clone, PartialEq, Eq)]
struct CpuStat {
    overall: Jiffies,
    cores: Vec<CoreJiffies>,
}

impl CpuStat {
    fn read() -> Result<Self, FileReadError> {
        let content = fs::read_to_string(CPU_STAT).map_err(|read_failure| {
            FileReadError::Unreadable(format!("{CPU_STAT}: {read_failure}"))
        })?;
        Self::parse(&content).ok_or_else(|| FileReadError::Unparsable(CPU_STAT.to_owned()))
    }

    fn parse(content: &str) -> Option<Self> {
        let mut overall = content.lines().next()?.split_whitespace();
        overall.next().filter(|label| *label == "cpu")?;
        Some(CpuStat {
            overall: Jiffies::parsed_counters(overall)?,
            cores: content.lines().filter_map(CoreJiffies::parse).collect(),
        })
    }
}

struct CpuStatSample {
    earlier: CpuStat,
    later: CpuStat,
}

impl CpuStatSample {
    fn take() -> Result<Self, FileReadError> {
        let earlier = CpuStat::read()?;
        thread::sleep(SAMPLE_GAP);
        let later = CpuStat::read()?;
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
