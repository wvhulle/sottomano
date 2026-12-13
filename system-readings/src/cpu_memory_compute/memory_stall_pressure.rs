use std::time::Duration;

use procfs::{Current, MemoryPressure, PressureRecord};
use uom::si::{f64::Ratio, ratio::percent};

use crate::{
    PolledSource, Source, blocking_background_work::blocking_poll,
    system_protocol_clients::sysfs_attribute_reads::FileReadError,
};

const MEMORY_STALL_PRESSURE_POLLING: Duration = Duration::from_secs(2);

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

impl Source for MemoryStallPressure {
    type SourceError = FileReadError;
    type SourceInputs = ();

    const NAME: &'static str = "RAM pressure";
}

impl PolledSource for MemoryStallPressure {
    const POLL_PERIOD: Duration = MEMORY_STALL_PRESSURE_POLLING;

    type PollState = ();

    async fn poll(
        (): &Self::SourceInputs,
        _poll_state: &mut (),
    ) -> Result<Self, Self::SourceError> {
        blocking_poll(read_memory_stall_pressure).await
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
