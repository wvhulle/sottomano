use std::{
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use futures::Stream;
use uom::si::{f64::Power, power::watt};

use crate::{
    SnapshotFetch, SnapshotSource,
    delivery_cadence_drivers::{DeliveryCadence, PeriodicPolling},
    system_protocol_clients::sysfs_attribute_reads::{
        FileReadError, list_dir, read_i64, read_trimmed,
    },
};

const CPU_POWER_POLLING: PeriodicPolling = PeriodicPolling::every(Duration::from_secs(3));

const POWERCAP: &str = "/sys/class/powercap";
const SAMPLE_GAP: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, PartialEq)]
pub struct CpuPower {
    pub zones: Vec<PowerZone>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PowerZone {
    pub name: String,
    pub draw: Power,
}

impl SnapshotSource for CpuPower {
    type Error = FileReadError;
    type StreamInputs = ();

    const NAME: &'static str = "CPU power";

    fn snapshot_stream((): Self::StreamInputs) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        CPU_POWER_POLLING.blocking_poll_deliveries(|| Ok(read_cpu_power()))
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::PeriodicPolling(CPU_POWER_POLLING)
    }
}

pub(super) struct EnergyCounter {
    pub(super) zone: PathBuf,
    pub(super) name: String,
    microjoules: i64,
    wraps_at: i64,
}

impl EnergyCounter {
    pub(super) fn read_all() -> Vec<Self> {
        list_dir(POWERCAP)
            .into_iter()
            .filter(|zone| {
                zone.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with("intel-rapl:"))
            })
            .filter_map(|zone| Self::read(&zone))
            .collect()
    }

    pub(super) fn read(zone: &Path) -> Option<Self> {
        Some(EnergyCounter {
            zone: zone.to_path_buf(),
            name: read_trimmed(zone.join("name"))?,
            microjoules: read_i64(zone.join("energy_uj"))?,
            wraps_at: read_i64(zone.join("max_energy_range_uj"))?,
        })
    }

    pub(super) fn draw_since(&self, earlier: &EnergyCounter, gap: Duration) -> Power {
        let spent = (self.microjoules - earlier.microjoules).rem_euclid(self.wraps_at + 1);
        Power::new::<watt>(spent as f64 / 1_000_000.0 / gap.as_secs_f64())
    }
}

fn read_cpu_power() -> CpuPower {
    let earlier = EnergyCounter::read_all();
    thread::sleep(SAMPLE_GAP);
    let later = EnergyCounter::read_all();
    let mut zones: Vec<PowerZone> = later
        .iter()
        .filter_map(|counter| {
            let before = earlier.iter().find(|before| before.zone == counter.zone)?;
            Some(PowerZone {
                name: counter.name.clone(),
                draw: counter.draw_since(before, SAMPLE_GAP),
            })
        })
        .collect();
    zones.sort_by(|first, second| first.name.cmp(&second.name));
    CpuPower { zones }
}
