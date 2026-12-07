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
    SnapshotFetch, SnapshotSource,
    delivery_cadence_drivers::{DeliveryCadence, PeriodicPolling},
    restarting_counters::count_since_counter_restart,
    system_protocol_clients::sysfs_attribute_reads::{FileReadError, read_field, unparsable_file},
};

const DISK_ACTIVITY_POLLING: PeriodicPolling = PeriodicPolling::every(SAMPLE_INTERVAL);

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

impl SnapshotSource for DiskActivity {
    type Error = FileReadError;
    type StreamInputs = KernelDevice;

    const NAME: &'static str = "Disk activity";

    fn snapshot_stream(disk: Self::StreamInputs) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        DISK_ACTIVITY_POLLING.poll_deliveries(move || Self::poll(disk.clone()))
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::PeriodicPolling(DISK_ACTIVITY_POLLING)
    }
}

impl DiskActivity {
    async fn poll(disk: KernelDevice) -> Result<Self, FileReadError> {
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
        let stat = disk.sysfs_dir().join("stat");
        let line = read_field(&stat)?;
        Ok(CounterSample {
            counters: BlockCounters::parse(&line).ok_or_else(|| unparsable_file(&stat))?,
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
                tracing::warn!("disk activity: stat line {line} is malformed: {parse_failure}");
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
