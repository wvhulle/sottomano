use std::{collections::HashSet, fs, path::PathBuf, time::Duration};

use futures::{Stream, StreamExt, TryStreamExt, stream};
use serde::{Deserialize, Serialize};
use zbus::{proxy, proxy::CacheProperties, zvariant::Type};

use crate::{
    BackoffSource, PushPolledSource, Source,
    backing_service_availability::Availability,
    blocking_background_work::PreparedOnce,
    system_protocol_clients::{
        dbus_desktop_buses::{BusReadError, SystemBus, name_owned},
        sysfs_attribute_reads::{list_dir, read_i64},
    },
};

const CLIGHTD_SERVICE: &str = "org.clightd.clightd";

#[proxy(
    interface = "org.clightd.clightd.Backlight",
    default_service = "org.clightd.clightd",
    default_path = "/org/clightd/clightd/Backlight",
    gen_blocking = false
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

const BACKLIGHT_RECHECK: Duration = Duration::from_secs(10);

impl Source for Vec<Backlight> {
    type SourceError = BusReadError;
    type SourceInputs = SystemBus;

    const NAME: &'static str = "Backlight";

    fn gate(
        system_bus: &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        name_owned(system_bus.connection.clone(), CLIGHTD_SERVICE).map(|availability| {
            match availability {
                Availability::Available => Ok(()),
                Availability::Unavailable => Err(BusReadError::Absent),
            }
        })
    }
}

impl PushPolledSource for Vec<Backlight> {
    type PollState = PreparedOnce<ClightdBacklightProxy<'static>>;

    fn change_triggers(
        system_bus: &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        stream::once(watched_backlight_changes(system_bus.connection.clone()))
            .try_flatten()
            .map_err(BusReadError::from)
    }

    async fn poll(
        system_bus: &Self::SourceInputs,
        backlight_proxy: &mut PreparedOnce<ClightdBacklightProxy<'static>>,
    ) -> Result<Self, Self::SourceError> {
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

    fn poll_period(&self) -> Duration {
        BACKLIGHT_RECHECK
    }
}

impl BackoffSource for Vec<Backlight> {
    const RETRY_DELAY: Duration = BACKLIGHT_RECHECK;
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

pub async fn system_backlight_proxy() -> zbus::Result<ClightdBacklightProxy<'static>> {
    let system = zbus::Connection::system().await?;
    proxy::Builder::new(&system)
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
        tracing::warn!("backlight: clightd listing failed: {backlight_failure}");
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

fn internal_names() -> HashSet<String> {
    fs::read_dir("/sys/class/backlight")
        .into_iter()
        .flatten()
        .filter_map(|listed_entry| {
            listed_entry
                .inspect_err(|list_failure| {
                    tracing::debug!(
                        "backlight: listing /sys/class/backlight failed: {list_failure}"
                    );
                })
                .ok()
        })
        .filter_map(|entry| {
            entry
                .file_name()
                .into_string()
                .inspect_err(|unicode_failure| {
                    tracing::warn!("backlight: device name {unicode_failure:?} is not utf-8");
                })
                .ok()
        })
        .collect()
}

#[must_use]
pub fn internal_brightness_frac() -> Option<f64> {
    let panel = first_backlight()?;
    let current = read_i64(panel.join("brightness"))?;
    let max = read_i64(panel.join("max_brightness")).filter(|max_level| *max_level > 0)?;
    Some((current as f64 / max as f64).clamp(0.0, 1.0))
}

fn first_backlight() -> Option<PathBuf> {
    let mut panels = list_dir("/sys/class/backlight");
    panels.sort();
    panels.into_iter().next()
}
