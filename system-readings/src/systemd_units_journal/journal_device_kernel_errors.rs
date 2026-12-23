use std::{
    io,
    time::{Duration, SystemTime},
};

use futures::{Stream, StreamExt};
use serde::Deserialize;
use systemd::journal::Journal;

use crate::{
    ReadCadence, Source,
    system_protocol_clients::journal_follow::{JournalEvent, JournalFollowError, journal_windows},
    systemd_units_journal::journal_record_fields::{JournalPriority, JournalTransport},
};

const DEVICE_ERROR_HORIZON: Duration = Duration::from_mins(10);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceKernelError {
    pub at: SystemTime,
    pub kernel_device: String,
    pub message: String,
}

#[derive(Debug, Deserialize)]
pub struct DeviceKernelRecord {
    #[serde(rename = "MESSAGE")]
    message: String,
    #[serde(rename = "_KERNEL_DEVICE")]
    kernel_device: String,
}

fn message_without_device_prefix(message: &str, kernel_device: &str) -> String {
    kernel_device
        .split_once(':')
        .and_then(|(_, device_name)| message.split_once(&format!("{device_name}: ")))
        .map_or(message, |(_, detail)| detail)
        .to_owned()
}

impl JournalEvent for DeviceKernelError {
    type Record = DeviceKernelRecord;
    type MatchInputs = ();

    const NAME: &'static str = "device kernel errors";
    const OPENS_USER_JOURNALS: bool = false;

    fn add_matches(journal: &mut Journal, (): &()) -> io::Result<()> {
        JournalTransport::Kernel.add_match(journal)?;
        JournalPriority::Warning.match_this_urgent_or_more(journal)
    }

    fn admit(record: DeviceKernelRecord, at: SystemTime) -> Option<Self> {
        Some(DeviceKernelError {
            at,
            message: message_without_device_prefix(&record.message, &record.kernel_device),
            kernel_device: record.kernel_device,
        })
    }

    fn at(&self) -> SystemTime {
        self.at
    }

    fn expires_at(&self) -> SystemTime {
        self.at + DEVICE_ERROR_HORIZON
    }
}

#[derive(Debug, Clone, Default)]
pub struct DeviceKernelErrors {
    pub errors: Vec<DeviceKernelError>,
}

#[derive(Debug, Clone, Hash)]
pub struct DeviceKernelErrorsSource;

impl Source for DeviceKernelErrorsSource {
    type Value = DeviceKernelErrors;
    type SourceError = JournalFollowError;

    const NAME: &'static str = "Kernel messages";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<DeviceKernelErrors, Self::SourceError>> + Send + 'static {
        journal_windows::<DeviceKernelError>(())
            .map(|window| window.map(|errors| DeviceKernelErrors { errors }))
            .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}
