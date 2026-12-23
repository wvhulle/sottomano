use std::{collections::HashSet, time::Duration};

use futures::{Stream, StreamExt, TryStreamExt, stream, stream::FusedStream};
use serde::{Deserialize, Serialize};
use udev::Device;
use zbus::{Type, proxy, proxy::CacheProperties};

use crate::{
    PushPolledSource, ReadCadence, Source,
    backing_service_availability::Availability,
    blocking_background_work::PreparedOnce,
    source_loops::{SamplingNeed, push_poll_cadence, push_poll_loop},
    system_protocol_clients::{
        dbus_desktop_buses::{BusReadError, SystemBus, name_owned},
        udev_device_attributes::DeviceAttributes,
        udev_device_events::subsystem_devices,
    },
};

const CLIGHTD_SERVICE: &str = "org.clightd.clightd";
const BACKLIGHT_SUBSYSTEM: &str = "backlight";

#[proxy(
    interface = "org.clightd.clightd.Backlight",
    default_service = "org.clightd.clightd",
    default_path = "/org/clightd/clightd/Backlight"
)]
pub trait ClightdBacklight {
    fn get_all(&self, serial: &str) -> zbus::Result<Vec<BacklightSample>>;
    fn set(&self, target: f64, smooth: Smooth, serial: &str) -> zbus::Result<bool>;
    #[zbus(signal)]
    fn changed(&self, serial: &str, fraction: f64) -> zbus::Result<()>;
}

#[derive(Debug, Deserialize, Type)]
struct BacklightSample {
    serial: String,
    fraction: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BacklightKind {
    Internal,
    External,
}

#[derive(Debug, Serialize, Type)]
pub struct Smooth {
    pub enabled: bool,
    pub step: f64,
    pub timeout: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Backlight {
    pub serial: String,
    pub kind: BacklightKind,
    pub percent: i64,
}

const EXTERNAL_BACKLIGHT_RECHECK: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Hash)]
pub struct BacklightsSource {
    pub system_bus: SystemBus,
}

impl Source for BacklightsSource {
    type Value = Vec<Backlight>;
    type SourceError = BusReadError;

    const NAME: &'static str = "Backlight";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let system_bus = &self.system_bus;
        name_owned(system_bus.connection.clone(), CLIGHTD_SERVICE).map(|availability| {
            match availability {
                Availability::Available => Ok(()),
                Availability::Unavailable => Err(BusReadError::Absent),
            }
        })
    }

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        push_poll_loop(self)
    }

    fn read_cadence(value: &Self::Value) -> ReadCadence {
        push_poll_cadence::<Self>(value)
    }
}

impl PushPolledSource for BacklightsSource {
    type PollState = PreparedOnce<ClightdBacklightProxy<'static>>;

    fn change_triggers(
        &self,
    ) -> impl FusedStream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let system_bus = &self.system_bus;
        stream::once(watched_backlight_changes(system_bus.connection.clone()))
            .try_flatten()
            .map_err(BusReadError::from)
            .fuse()
    }

    async fn poll(
        &self,
        backlight_proxy: &mut PreparedOnce<ClightdBacklightProxy<'static>>,
    ) -> Result<Vec<Backlight>, Self::SourceError> {
        let system_bus = &self.system_bus;
        let proxy = match backlight_proxy {
            PreparedOnce::Prepared(proxy) => proxy.clone(),
            PreparedOnce::Unprepared => {
                let proxy: ClightdBacklightProxy<'static> =
                    proxy::Builder::new(&system_bus.connection)
                        .cache_properties(CacheProperties::No)
                        .build()
                        .await?;
                *backlight_proxy = PreparedOnce::Prepared(proxy.clone());
                proxy
            }
        };
        Ok(proxy.get_all("").await.map(backlights)?)
    }

    fn poll_period(_value: &Self::Value) -> Duration {
        EXTERNAL_BACKLIGHT_RECHECK
    }

    fn sampling_need(value: &Self::Value) -> SamplingNeed {
        if value
            .iter()
            .any(|backlight| backlight.kind == BacklightKind::External)
        {
            SamplingNeed::KeepSampling
        } else {
            SamplingNeed::Settled
        }
    }
}

async fn watched_backlight_changes(
    system: zbus::Connection,
) -> zbus::Result<impl Stream<Item = zbus::Result<()>> + Send + 'static> {
    let proxy: ClightdBacklightProxy<'static> = proxy::Builder::new(&system)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    Ok(proxy.receive_changed().await?.map(|_| Ok(())))
}

pub async fn system_backlight_proxy(
    system_bus: &SystemBus,
) -> zbus::Result<ClightdBacklightProxy<'static>> {
    proxy::Builder::new(&system_bus.connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await
}

pub async fn poll_all(system_bus: SystemBus) -> Vec<Backlight> {
    let listed_backlights =
        match proxy::Builder::<ClightdBacklightProxy<'static>>::new(&system_bus.connection)
            .cache_properties(CacheProperties::No)
            .build()
            .await
        {
            Ok(proxy) => proxy.get_all("").await.map(backlights),
            Err(proxy_failure) => Err(proxy_failure),
        };
    listed_backlights.unwrap_or_else(|backlight_failure| {
        tracing::warn!(error = %backlight_failure, "backlight: clightd listing failed");
        Vec::new()
    })
}

fn backlights(samples: Vec<BacklightSample>) -> Vec<Backlight> {
    let internal = internal_names();
    let mut list: Vec<Backlight> = samples
        .into_iter()
        .map(|sample| {
            let kind = if internal.contains(&sample.serial) {
                BacklightKind::Internal
            } else {
                BacklightKind::External
            };
            #[allow(clippy::cast_possible_truncation)]
            let percent = (sample.fraction * 100.0).round() as i64;
            Backlight {
                serial: sample.serial,
                kind,
                percent,
            }
        })
        .collect();
    list.sort_by(|left_display, right_display| left_display.serial.cmp(&right_display.serial));
    list
}

fn backlight_devices() -> Vec<Device> {
    subsystem_devices(BACKLIGHT_SUBSYSTEM)
        .inspect_err(|enumeration_failure| {
            tracing::warn!(error = %enumeration_failure, "backlight: cannot enumerate panels");
        })
        .ok()
        .unwrap_or_default()
}

fn internal_names() -> HashSet<String> {
    backlight_devices()
        .iter()
        .filter_map(|panel| {
            let Some(panel_name) = panel.sysname().to_str() else {
                tracing::warn!(panel = %panel.syspath().display(), "backlight: device name is not utf-8");
                return None;
            };
            Some(panel_name.to_owned())
        })
        .collect()
}

#[must_use]
pub fn internal_brightness_frac() -> Option<f64> {
    let panel = backlight_devices().into_iter().next()?;
    let current: f64 = panel.parsed_attribute("brightness")?;
    let max: f64 = panel
        .parsed_attribute("max_brightness")
        .filter(|max_level| *max_level > 0.0)?;
    Some((current / max).clamp(0.0, 1.0))
}
