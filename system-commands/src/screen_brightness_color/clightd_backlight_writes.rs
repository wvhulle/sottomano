use futures::{StreamExt, stream};
use sottomano_system_readings::{
    screen_brightness_color::clightd_backlight::{self, Backlight, Smooth, poll_all},
    system_protocol_clients::dbus_desktop_buses::{SessionBus, SystemBus},
};

use crate::{screen_brightness_color::clight_calibration_writes, sink_write_errors::BusWriteError};

pub async fn set(
    session_bus: SessionBus,
    system_bus: SystemBus,
    serial: String,
    percent: i64,
) -> Result<(), BusWriteError> {
    let frac = percent.clamp(0, 100) as f64 / 100.0;
    clight_calibration_writes::pause_auto_calib(&session_bus).await;
    clightd_set(&system_bus, &serial, frac).await
}

pub async fn halt_ramp(system_bus: &SystemBus) {
    stream::iter(poll_all(system_bus.clone()).await)
        .for_each(
            async |Backlight {
                       serial, percent, ..
                   }| {
                let current_fraction = percent as f64 / 100.0;
                if let Err(halt_failure) = clightd_set(system_bus, &serial, current_fraction).await
                {
                    tracing::warn!(%serial, error = %halt_failure, "backlight: halting the ramp");
                }
            },
        )
        .await;
}

async fn clightd_set(system_bus: &SystemBus, serial: &str, frac: f64) -> Result<(), BusWriteError> {
    let proxy = clightd_backlight::system_backlight_proxy(system_bus)
        .await
        .map_err(|_| BusWriteError::ServiceUnreachable("clightd"))?;
    let instant_change = Smooth {
        enabled: false,
        step: 0.0,
        timeout: 0,
    };
    if proxy.set(frac, instant_change, serial).await? {
        Ok(())
    } else {
        Err(BusWriteError::Refused)
    }
}
