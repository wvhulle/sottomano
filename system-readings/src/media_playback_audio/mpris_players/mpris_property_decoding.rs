use std::{fmt::Display, str::FromStr, time::Instant};

use tokio::time::Duration;
use zbus::{ObjectPath, OwnedObjectPath, Variant};

use super::{PlayerSetting, Progress, QueueOrder, SeekMode};
use crate::system_protocol_clients::dbus_desktop_buses::{Properties, prop, text_prop};

pub(super) const NO_TRACK: &str = "/org/mpris/MediaPlayer2/TrackList/NoTrack";

impl SeekMode {
    pub(super) fn declared(metadata: &Properties) -> Self {
        let Some(track) = declared_track_path(metadata) else {
            return Self::Relative;
        };
        if track.as_str() == NO_TRACK {
            return Self::Relative;
        }
        Self::Absolute(track)
    }
}

fn declared_track_path(metadata: &Properties) -> Option<OwnedObjectPath> {
    match &**metadata.get("mpris:trackid")? {
        Variant::ObjectPath(track_path) => Some(track_path.clone().into()),
        Variant::Str(track_text) => ObjectPath::try_from(track_text.as_str())
            .map(OwnedObjectPath::from)
            .inspect_err(|path_failure| {
                tracing::warn!(%track_text, error = %path_failure, "mpris: mpris:trackid is not an object path");
            })
            .ok(),
        other_value => {
            tracing::warn!(signature = %other_value.value_signature(), "mpris: mpris:trackid has an unexpected type");
            None
        }
    }
}

impl Progress {
    pub(super) fn declared(player: &Properties, metadata: &Properties) -> Self {
        Self::timed(player, metadata).unwrap_or(Self::Untimed)
    }

    fn timed(player: &Properties, metadata: &Properties) -> Option<Self> {
        let length = length(metadata).filter(|length| !length.is_zero())?;
        let signed_position = prop::<i64>(player, "Position")?;
        let position = u64::try_from(signed_position)
            .inspect_err(|_| {
                tracing::warn!(%signed_position, "mpris: player reports negative position");
            })
            .ok()?;
        let rate = prop::<f64>(player, "Rate")?;
        Some(Self::Timed {
            position: Duration::from_micros(position),
            sampled_at: Instant::now(),
            length,
            rate,
        })
    }
}

pub(super) fn controllable_setting<Setting>(
    player: &Properties,
    setting: Setting,
) -> PlayerSetting<Setting> {
    if prop(player, "CanControl").unwrap_or(false) {
        PlayerSetting::Controllable(setting)
    } else {
        PlayerSetting::Uncontrollable
    }
}

pub(super) fn declared_queue_order(player: &Properties) -> Option<QueueOrder> {
    let shuffled = prop::<bool>(player, "Shuffle")?;
    Some(if shuffled {
        QueueOrder::Shuffled
    } else {
        QueueOrder::InOrder
    })
}

pub(super) fn artists(metadata: &Properties) -> Vec<String> {
    prop::<Vec<String>>(metadata, "xesam:artist")
        .unwrap_or_default()
        .into_iter()
        .filter(|artist| !artist.trim().is_empty())
        .collect()
}

pub(super) fn parsed<Parsed: FromStr>(metadata: &Properties, key: &str) -> Option<Parsed>
where
    Parsed::Err: Display,
{
    let raw_text = text_prop(metadata, key)?;
    raw_text
        .parse()
        .inspect_err(|parse_failure| {
            tracing::warn!(%key, ?raw_text, error = %parse_failure, "mpris: property has invalid value");
        })
        .ok()
}

fn length(metadata: &Properties) -> Option<Duration> {
    let value = metadata.get("mpris:length")?;
    if let Ok(micros) = u64::try_from(value) {
        return Some(Duration::from_micros(micros));
    }
    let signed_micros = i64::try_from(value)
        .inspect_err(|type_mismatch| {
            tracing::warn!(%type_mismatch, "mpris: mpris:length has an unexpected type");
        })
        .ok()?;
    let micros = u64::try_from(signed_micros)
        .inspect_err(|_| {
            tracing::warn!(%signed_micros, "mpris: mpris:length is negative");
        })
        .ok()?;
    Some(Duration::from_micros(micros))
}
