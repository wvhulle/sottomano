use futures::{StreamExt, stream};
use sottomano_system_readings::{
    screen_brightness_color::clightd_backlight::{self, Backlight, Smooth, poll_all},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};

use crate::{screen_brightness_color::clight_calibration_writes, sink_write_errors::BusWriteError};

pub async fn set(serial: String, percent: i64) -> Result<(), BusWriteError> {
    let frac = percent.clamp(0, 100) as f64 / 100.0;
    clight_calibration_writes::pause_auto_calib().await;
    clightd_set(&serial, frac).await
}

pub async fn halt_ramp() {
    let system_bus = match zbus::Connection::system().await {
        Ok(connection) => SystemBus { connection },
        Err(connect_failure) => {
            tracing::warn!("backlight: no system bus to halt the ramp: {connect_failure}");
            return;
        }
    };
    stream::iter(poll_all(system_bus).await)
        .for_each(
            async |Backlight {
                       serial, percent, ..
                   }| {
                let current_fraction = percent as f64 / 100.0;
                if let Err(halt_failure) = clightd_set(&serial, current_fraction).await {
                    tracing::warn!("backlight {serial}: halting the ramp: {halt_failure}");
                }
            },
        )
        .await;
}

async fn clightd_set(serial: &str, frac: f64) -> Result<(), BusWriteError> {
    let proxy = clightd_backlight::system_backlight_proxy()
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
