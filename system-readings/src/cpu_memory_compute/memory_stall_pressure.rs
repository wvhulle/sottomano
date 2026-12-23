use std::time::Duration;

use futures::Stream;
use procfs::{Current, MemoryPressure, PressureRecord};
use uom::si::{f64::Ratio, ratio::percent};

use crate::{
    PolledSource, ReadCadence, Source, blocking_background_work::blocking_poll,
    source_loops::poll_loop, system_protocol_clients::sysfs_attribute_reads::FileReadError,
};

const MEMORY_STALL_PRESSURE_POLLING: Duration = Duration::from_secs(2);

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

#[derive(Debug, Clone, Hash)]
pub struct MemoryStallPressureSource;

impl Source for MemoryStallPressureSource {
    type Value = MemoryStallPressure;
    type SourceError = FileReadError;

    const NAME: &'static str = "RAM pressure";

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

impl PolledSource for MemoryStallPressureSource {
    const POLL_PERIOD: Duration = MEMORY_STALL_PRESSURE_POLLING;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<MemoryStallPressure, Self::SourceError> {
        blocking_poll(read_memory_stall_pressure).await
    }
}

fn read_memory_stall_pressure() -> Result<MemoryStallPressure, FileReadError> {
    let pressure = MemoryPressure::current()?;
    Ok(MemoryStallPressure {
        some: StallAverages::from(&pressure.some),
        full: StallAverages::from(&pressure.full),
    })
}
