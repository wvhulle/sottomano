use std::time::{Duration, Instant};

use futures::Stream;
use tokio::time::sleep;
use uom::si::{
    f64::{Information, InformationRate, Ratio, Time},
    information::byte,
    ratio::ratio,
    time::{millisecond, second},
};

use super::block_filesystem_mounts::KernelDevice;
use crate::{
    PolledSource, ReadCadence, Source,
    restarting_counters::count_since_counter_restart,
    source_loops::poll_loop,
    system_protocol_clients::{
        sysfs_attribute_reads::{FileReadError, KernelReportError},
        udev_device_attributes::DeviceAttributes,
    },
};

const DISK_ACTIVITY_POLLING: Duration = SAMPLE_INTERVAL;

const SAMPLE_INTERVAL: Duration = Duration::from_secs(3);
const SAMPLE_WINDOW: Duration = Duration::from_secs(1);
const SECTOR_BYTES: f64 = 512.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskTransferDirection {
    Read,
    Write,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiskTransfer {
    pub disk: String,
    pub rate: InformationRate,
    pub disk_busy: Ratio,
    pub direction: DiskTransferDirection,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiskActivity {
    pub read: DiskTransfer,
    pub write: DiskTransfer,
}

#[derive(Debug, Clone, Hash)]
pub struct DiskActivitySource {
    pub kernel_device: KernelDevice,
}

impl Source for DiskActivitySource {
    type Value = DiskActivity;
    type SourceError = FileReadError;

    const NAME: &'static str = "Disk activity";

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

impl PolledSource for DiskActivitySource {
    const POLL_PERIOD: Duration = DISK_ACTIVITY_POLLING;

    type PollState = ();

    #[expect(
        clippy::disallowed_methods,
        reason = "disk activity is the difference between two counter samples a fixed window \
                  apart inside one read"
    )]
    async fn poll(&self, _poll_state: &mut ()) -> Result<DiskActivity, Self::SourceError> {
        let kernel_device = &self.kernel_device;
        let disk = kernel_device.clone();
        let earlier = CounterSample::take(&disk)?;
        sleep(SAMPLE_WINDOW).await;
        let later = CounterSample::take(&disk)?;
        Ok(later
            .counters
            .activity_since(&earlier.counters, later.at - earlier.at, later.disk))
    }
}

struct CounterSample {
    disk: String,
    counters: BlockCounters,
    at: Instant,
}

impl CounterSample {
    fn take(disk: &KernelDevice) -> Result<Self, FileReadError> {
        let line = disk
            .device()
            .ok_or(KernelReportError::BlockDeviceAbsent)?
            .attribute_text("stat")
            .ok_or(KernelReportError::BlockCountersUnreadable)?;
        Ok(CounterSample {
            counters: BlockCounters::parse(&line)
                .ok_or(KernelReportError::BlockCountersUnreadable)?,
            disk: disk.name.clone(),
            at: Instant::now(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BlockCounters {
    sectors_read: u64,
    sectors_written: u64,
    busy_milliseconds: u64,
}

impl BlockCounters {
    fn parse(line: &str) -> Option<Self> {
        let fields: Vec<u64> = line
            .split_whitespace()
            .map(str::parse)
            .collect::<Result<_, _>>()
            .inspect_err(|parse_failure| {
                tracing::warn!(%line, error = %parse_failure, "disk activity: stat line is malformed");
            })
            .ok()?;
        Some(BlockCounters {
            sectors_read: *fields.get(2)?,
            sectors_written: *fields.get(6)?,
            busy_milliseconds: *fields.get(9)?,
        })
    }

    fn activity_since(&self, earlier: &Self, elapsed: Duration, disk: String) -> DiskActivity {
        let elapsed = Time::new::<second>(elapsed.as_secs_f64());
        let rate = |now: u64, was: u64| -> InformationRate {
            let sectors = count_since_counter_restart("disk sectors", now, was) as f64;
            (Information::new::<byte>(sectors * SECTOR_BYTES) / elapsed).into()
        };
        let busy = Time::new::<millisecond>(count_since_counter_restart(
            "disk busy time",
            self.busy_milliseconds,
            earlier.busy_milliseconds,
        ) as f64);
        let disk_busy = (busy / elapsed).min(Ratio::new::<ratio>(1.0));
        DiskActivity {
            read: DiskTransfer {
                disk: disk.clone(),
                rate: rate(self.sectors_read, earlier.sectors_read),
                disk_busy,
                direction: DiskTransferDirection::Read,
            },
            write: DiskTransfer {
                disk,
                rate: rate(self.sectors_written, earlier.sectors_written),
                disk_busy,
                direction: DiskTransferDirection::Write,
            },
        }
    }
}
