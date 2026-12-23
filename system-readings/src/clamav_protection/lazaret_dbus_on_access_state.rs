use std::convert::identity;

use futures::{Stream, StreamExt};
use protection_status_proxy::{OnAccessState, on_access_state_changes};

use crate::{
    ReadCadence, Source,
    clamav_protection::lazaret_followed_deliveries,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
};

#[derive(Debug, Clone, Hash)]
pub struct OnAccessStateSource {
    pub session_bus: SessionBus,
}

impl Source for OnAccessStateSource {
    type Value = OnAccessState;
    type SourceError = BusReadError;

    const NAME: &'static str = "On-access scanning";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<OnAccessState, Self::SourceError>> + Send + 'static {
        let session_bus = self.session_bus;
        lazaret_followed_deliveries(session_bus, on_access_state_changes, identity).fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}
