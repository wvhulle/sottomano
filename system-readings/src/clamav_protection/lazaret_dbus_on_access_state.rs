use std::convert::identity;

use futures::{StreamExt, stream::FusedStream};
use protection_status_proxy::{OnAccessState, on_access_state_changes};

use crate::{
    PushedSource, Source,
    clamav_protection::lazaret_followed_deliveries,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
};

impl Source for OnAccessState {
    type SourceError = BusReadError;
    type SourceInputs = SessionBus;

    const NAME: &'static str = "On-access scanning";
}

impl PushedSource for OnAccessState {
    fn pushed_values(
        session_bus: SessionBus,
    ) -> impl FusedStream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        lazaret_followed_deliveries(session_bus, on_access_state_changes, identity).fuse()
    }
}
