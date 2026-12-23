use std::convert::identity;

use futures::{StreamExt, stream::FusedStream};
use protection_status_proxy::{ManualScan, manual_scan_changes};

use crate::{
    PushedSource, Source,
    clamav_protection::lazaret_followed_deliveries,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
};

#[derive(Debug, Clone, Hash)]
pub struct ManualScanSource {
    pub session_bus: SessionBus,
}

impl Source for ManualScanSource {
    type Value = ManualScan;
    type SourceError = BusReadError;

    const NAME: &'static str = "Manual scan";
}

impl PushedSource for ManualScanSource {
    fn pushed_values(
        self,
    ) -> impl FusedStream<Item = Result<ManualScan, Self::SourceError>> + Send + 'static {
        let session_bus = self.session_bus;
        lazaret_followed_deliveries(session_bus, manual_scan_changes, identity).fuse()
    }
}
