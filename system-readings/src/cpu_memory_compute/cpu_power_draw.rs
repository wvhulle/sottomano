use std::{path::PathBuf, thread, time::Duration};

use futures::Stream;
use uom::si::{
    energy::microjoule,
    f64::{Energy, Power, Time},
    time::second,
};

use crate::{
    PolledSource, ReadCadence, Source,
    blocking_background_work::blocking_poll,
    source_loops::poll_loop,
    system_protocol_clients::{
        sysfs_attribute_reads::FileReadError, udev_device_attributes::DeviceAttributes,
        udev_device_events::subsystem_devices,
    },
};

const CPU_POWER_POLLING: Duration = Duration::from_secs(3);

const POWERCAP_SUBSYSTEM: &str = "powercap";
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

#[derive(Debug, Clone, Hash)]
pub struct CpuPowerSource;

impl Source for CpuPowerSource {
    type Value = CpuPower;
    type SourceError = FileReadError;

    const NAME: &'static str = "CPU power";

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

impl PolledSource for CpuPowerSource {
    const POLL_PERIOD: Duration = CPU_POWER_POLLING;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<CpuPower, Self::SourceError> {
        blocking_poll(move || Ok(read_cpu_power())).await
    }
}

pub(super) struct EnergyCounter {
    pub(super) zone: PathBuf,
    pub(super) name: String,
    consumed: Energy,
    counter_range: Energy,
}

impl EnergyCounter {
    pub(super) fn read_all() -> Vec<Self> {
        subsystem_devices(POWERCAP_SUBSYSTEM)
            .inspect_err(|enumeration_failure| {
                tracing::warn!(error = %enumeration_failure, "cpu power: cannot enumerate powercap zones");
            })
            .ok()
            .unwrap_or_default()
            .into_iter()
            .filter(|zone| {
                zone.sysname()
                    .to_str()
                    .is_some_and(|name| name.starts_with("intel-rapl:"))
            })
            .filter_map(|zone| {
                Some(EnergyCounter {
                    name: zone.attribute_text("name")?,
                    consumed: Energy::new::<microjoule>(zone.parsed_attribute("energy_uj")?),
                    counter_range: Energy::new::<microjoule>(
                        zone.parsed_attribute::<f64>("max_energy_range_uj")? + 1.0,
                    ),
                    zone: zone.syspath().to_path_buf(),
                })
            })
            .collect()
    }

    pub(super) fn draw_since(&self, earlier: &EnergyCounter, gap: Duration) -> Power {
        let counted = self.consumed - earlier.consumed;
        let spent = if counted < Energy::new::<microjoule>(0.0) {
            counted + self.counter_range
        } else {
            counted
        };
        spent / Time::new::<second>(gap.as_secs_f64())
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
    zones.sort_by(|earlier_zone, later_zone| earlier_zone.name.cmp(&later_zone.name));
    CpuPower { zones }
}
