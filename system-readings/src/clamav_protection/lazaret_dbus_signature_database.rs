use std::convert::identity;

use futures::{Stream, StreamExt};
use protection_status_proxy::{DatabaseReading, signature_database_changes};

use crate::{
    ReadCadence, Source,
    clamav_protection::lazaret_followed_deliveries,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
};

#[derive(Debug, Clone, Hash)]
pub struct DatabaseReadingSource {
    pub session_bus: SessionBus,
}

impl Source for DatabaseReadingSource {
    type Value = DatabaseReading;
    type SourceError = BusReadError;

    const NAME: &'static str = "Signature database";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<DatabaseReading, Self::SourceError>> + Send + 'static {
        let session_bus = self.session_bus;
        lazaret_followed_deliveries(session_bus, signature_database_changes, identity).fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}
