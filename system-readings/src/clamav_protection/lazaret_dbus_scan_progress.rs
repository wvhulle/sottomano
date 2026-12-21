use std::convert::identity;

use futures::{StreamExt, stream::FusedStream};
use protection_status_proxy::{ScanProgress, scan_progress_changes};

use crate::{
    PushedSource, Source,
    clamav_protection::lazaret_followed_deliveries,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
};

impl Source for ScanProgress {
    type SourceError = BusReadError;
    type SourceInputs = SessionBus;

    const NAME: &'static str = "Scan";
}

impl PushedSource for ScanProgress {
    fn pushed_values(
        session_bus: SessionBus,
    ) -> impl FusedStream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        lazaret_followed_deliveries(session_bus, scan_progress_changes, identity).fuse()
    }
}
