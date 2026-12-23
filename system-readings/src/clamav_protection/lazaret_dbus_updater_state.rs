use std::convert::identity;

use futures::{Stream, StreamExt};
use protection_status_proxy::{UpdaterState, updater_state_changes};

use crate::{
    ReadCadence, Source,
    clamav_protection::lazaret_followed_deliveries,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
};

#[derive(Debug, Clone, Hash)]
pub struct UpdaterStateSource {
    pub session_bus: SessionBus,
}

impl Source for UpdaterStateSource {
    type Value = UpdaterState;
    type SourceError = BusReadError;

    const NAME: &'static str = "Signature updater";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<UpdaterState, Self::SourceError>> + Send + 'static {
        let session_bus = self.session_bus;
        lazaret_followed_deliveries(session_bus, updater_state_changes, identity).fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}
