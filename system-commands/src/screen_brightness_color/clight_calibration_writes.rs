use std::{fs, path::Path};

use sottomano_system_readings::{
    screen_brightness_color::clight_auto_brightness::{
        BrightnessCalibration, ClightDaemonProxy, ConfBacklightProxy, config_file,
        current_calibration,
    },
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus, SystemBus},
};
use zbus::proxy::CacheProperties;

use crate::screen_brightness_color::clightd_backlight_writes;

fn persist(calibration: BrightnessCalibration) {
    let Some(file) = config_file() else {
        return;
    };
    let value = match calibration {
        BrightnessCalibration::Fixed => "true",
        BrightnessCalibration::FromWebcam => "false",
    };
    let contents = format!("backlight:\n{{\n    no_auto_calibration = {value};\n}};\n");
    if let Err(write_failure) = fs::write::<&Path, String>(&file, contents) {
        tracing::warn!(
            "clight: persisting the calibration to {}: {write_failure}",
            file.display()
        );
    }
}

pub async fn pause_auto_calib(session_bus: &SessionBus) {
    if let Err(pause_failure) = set_calibration(session_bus, BrightnessCalibration::Fixed).await {
        tracing::debug!("clight: pausing webcam calibration: {pause_failure}");
    }
    persist(BrightnessCalibration::Fixed);
}

pub async fn flip(session_bus: SessionBus, system_bus: SystemBus) -> Result<(), BusReadError> {
    let wanted_calibration = match current_calibration(&session_bus).await {
        Ok(BrightnessCalibration::FromWebcam) => BrightnessCalibration::Fixed,
        Ok(BrightnessCalibration::Fixed) => BrightnessCalibration::FromWebcam,
        Err(read_failure) => {
            tracing::warn!(
                "clight: calibration unknown, enabling webcam calibration: {read_failure}"
            );
            BrightnessCalibration::FromWebcam
        }
    };
    let outcome = set_calibration(&session_bus, wanted_calibration).await;
    match wanted_calibration {
        BrightnessCalibration::Fixed => clightd_backlight_writes::halt_ramp(&system_bus).await,
        BrightnessCalibration::FromWebcam => capture(&session_bus).await,
    }
    persist(wanted_calibration);
    outcome
}

async fn set_calibration(
    session_bus: &SessionBus,
    calibration: BrightnessCalibration,
) -> Result<(), BusReadError> {
    ConfBacklightProxy::builder(&session_bus.connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?
        .set_no_auto_calib(calibration == BrightnessCalibration::Fixed)
        .await?;
    Ok(())
}

async fn capture(session_bus: &SessionBus) {
    let captured = async {
        ClightDaemonProxy::builder(&session_bus.connection)
            .cache_properties(CacheProperties::No)
            .build()
            .await?
            .capture(true, false)
            .await
    };
    if let Err(capture_failure) = captured.await {
        tracing::warn!("clight: capturing webcam light: {capture_failure}");
    }
}
