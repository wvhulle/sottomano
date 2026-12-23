use std::convert::identity;

use futures::{Stream, StreamExt};
use protection_status_proxy::{ScheduledScan, scheduled_scan_changes};

use crate::{
    ReadCadence, Source,
    clamav_protection::lazaret_followed_deliveries,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
};

#[derive(Debug, Clone, Hash)]
pub struct ScheduledScanSource {
    pub session_bus: SessionBus,
}

impl Source for ScheduledScanSource {
    type Value = ScheduledScan;
    type SourceError = BusReadError;

    const NAME: &'static str = "Scheduled scan";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<ScheduledScan, Self::SourceError>> + Send + 'static {
        let session_bus = self.session_bus;
        lazaret_followed_deliveries(session_bus, scheduled_scan_changes, identity).fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}
