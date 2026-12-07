use std::time::Duration;

use futures::Stream;
use procfs::{Current, MemoryPressure, PressureRecord};
use uom::si::{f64::Ratio, ratio::percent};

use crate::{
    SnapshotFetch, SnapshotSource,
    delivery_cadence_drivers::{DeliveryCadence, PeriodicPolling},
    system_protocol_clients::sysfs_attribute_reads::FileReadError,
};

const MEMORY_STALL_PRESSURE_POLLING: PeriodicPolling =
    PeriodicPolling::every(Duration::from_secs(2));

const MEMORY_PRESSURE: &str = "/proc/pressure/memory";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StallAverages {
    pub last_10_seconds: Ratio,
    pub last_minute: Ratio,
    pub last_5_minutes: Ratio,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MemoryStallPressure {
    pub some: StallAverages,
    pub full: StallAverages,
}

impl From<&PressureRecord> for StallAverages {
    fn from(record: &PressureRecord) -> Self {
        Self {
            last_10_seconds: Ratio::new::<percent>(f64::from(record.avg10)),
            last_minute: Ratio::new::<percent>(f64::from(record.avg60)),
            last_5_minutes: Ratio::new::<percent>(f64::from(record.avg300)),
        }
    }
}

impl SnapshotSource for MemoryStallPressure {
    type Error = FileReadError;
    type StreamInputs = ();

    const NAME: &'static str = "RAM pressure";

    fn snapshot_stream((): Self::StreamInputs) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        MEMORY_STALL_PRESSURE_POLLING.blocking_poll_deliveries(read_memory_stall_pressure)
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::PeriodicPolling(MEMORY_STALL_PRESSURE_POLLING)
    }
}

fn read_memory_stall_pressure() -> Result<MemoryStallPressure, FileReadError> {
    let pressure = MemoryPressure::current()
        .map_err(|_| FileReadError::Unreadable(MEMORY_PRESSURE.to_owned()))?;
    Ok(MemoryStallPressure {
        some: StallAverages::from(&pressure.some),
        full: StallAverages::from(&pressure.full),
    })
}
