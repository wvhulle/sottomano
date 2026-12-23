use std::convert::identity;

use futures::{Stream, StreamExt};
use protection_status_proxy::{ReductionsReading, protection_reduction_changes};

use crate::{
    ReadCadence, Source,
    clamav_protection::lazaret_followed_deliveries,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
};

#[derive(Debug, Clone, Hash)]
pub struct ReductionsReadingSource {
    pub session_bus: SessionBus,
}

impl Source for ReductionsReadingSource {
    type Value = ReductionsReading;
    type SourceError = BusReadError;

    const NAME: &'static str = "Reduced settings";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<ReductionsReading, Self::SourceError>> + Send + 'static {
        let session_bus = self.session_bus;
        lazaret_followed_deliveries(session_bus, protection_reduction_changes, identity).fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}
