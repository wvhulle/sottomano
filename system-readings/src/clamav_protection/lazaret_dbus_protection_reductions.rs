use std::convert::identity;

use futures::{StreamExt, stream::FusedStream};
use protection_status_proxy::{ReductionsReading, protection_reduction_changes};

use crate::{
    PushedSource, Source,
    clamav_protection::lazaret_followed_deliveries,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
};

impl Source for ReductionsReading {
    type SourceError = BusReadError;
    type SourceInputs = SessionBus;

    const NAME: &'static str = "Reduced settings";
}

impl PushedSource for ReductionsReading {
    fn pushed_values(
        session_bus: SessionBus,
    ) -> impl FusedStream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        lazaret_followed_deliveries(session_bus, protection_reduction_changes, identity).fuse()
    }
}
