use std::convert::identity;

use futures::{StreamExt, stream::FusedStream};
use protection_status_proxy::{DatabaseReading, signature_database_changes};

use crate::{
    PushedSource, Source,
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
}

impl PushedSource for DatabaseReadingSource {
    fn pushed_values(
        self,
    ) -> impl FusedStream<Item = Result<DatabaseReading, Self::SourceError>> + Send + 'static {
        let session_bus = self.session_bus;
        lazaret_followed_deliveries(session_bus, signature_database_changes, identity).fuse()
    }
}
