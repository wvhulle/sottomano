use std::time::Instant;

use uom::si::{
    f64::{Ratio, Time},
    ratio::ratio,
    time::{microsecond, second},
};

use super::{CoreDevice, core_devices};
use crate::system_protocol_clients::udev_device_attributes::DeviceAttributes;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoreDeepIdle {
    pub core: u32,
    pub share: Ratio,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct CoreIdleTime {
    core: u32,
    time: Time,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct IdleSnapshot {
    at: Instant,
    cores: Vec<CoreIdleTime>,
}

impl IdleSnapshot {
    pub(super) fn read() -> Self {
        IdleSnapshot {
            at: Instant::now(),
            cores: deepest_idle_times(),
        }
    }

    pub(super) fn deep_idle_since(&self, earlier: &IdleSnapshot) -> Vec<CoreDeepIdle> {
        let window = Time::new::<second>(
            self.at
                .checked_duration_since(earlier.at)
                .expect("the earlier idle snapshot was read first")
                .as_secs_f64(),
        );
        if window <= Time::new::<second>(0.0) {
            return Vec::new();
        }
        self.cores
            .iter()
            .filter_map(|later| {
                let before = earlier.cores.iter().find(|core| core.core == later.core)?;
                let share: Ratio = (later.time - before.time) / window;
                Some(CoreDeepIdle {
                    core: later.core,
                    share: share
                        .max(Ratio::new::<ratio>(0.0))
                        .min(Ratio::new::<ratio>(1.0)),
                })
            })
            .collect()
    }
}

fn deepest_idle_times() -> Vec<CoreIdleTime> {
    core_devices()
        .iter()
        .filter_map(|CoreDevice { core, device }| {
            let deepest_microseconds = (0u32..)
                .map_while(|state| {
                    device.parsed_attribute::<f64>(&format!("cpuidle/state{state}/time"))
                })
                .last()?;
            Some(CoreIdleTime {
                core: *core,
                time: Time::new::<microsecond>(deepest_microseconds),
            })
        })
        .collect()
}
