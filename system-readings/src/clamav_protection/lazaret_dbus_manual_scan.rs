use std::convert::identity;

use futures::{StreamExt, stream::FusedStream};
use protection_status_proxy::{ManualScan, manual_scan_changes};

use crate::{
    PushedSource, Source,
    clamav_protection::lazaret_followed_deliveries,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
};

impl Source for ManualScan {
    type SourceError = BusReadError;
    type SourceInputs = SessionBus;

    const NAME: &'static str = "Manual scan";
}

impl PushedSource for ManualScan {
    fn pushed_values(
        session_bus: SessionBus,
    ) -> impl FusedStream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        lazaret_followed_deliveries(session_bus, manual_scan_changes, identity).fuse()
    }
}
