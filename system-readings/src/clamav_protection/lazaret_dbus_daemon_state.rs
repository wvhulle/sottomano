use std::convert::identity;

use futures::{StreamExt, stream::FusedStream};
use protection_status_proxy::{DaemonState, daemon_state_changes};

use crate::{
    PushedSource, Source,
    clamav_protection::lazaret_followed_deliveries,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
};

#[derive(Debug, Clone, Hash)]
pub struct DaemonStateSource {
    pub session_bus: SessionBus,
}

impl Source for DaemonStateSource {
    type Value = DaemonState;
    type SourceError = BusReadError;

    const NAME: &'static str = "Scanner daemon";
}

impl PushedSource for DaemonStateSource {
    fn pushed_values(
        self,
    ) -> impl FusedStream<Item = Result<DaemonState, Self::SourceError>> + Send + 'static {
        let session_bus = self.session_bus;
        lazaret_followed_deliveries(session_bus, daemon_state_changes, identity).fuse()
    }
}
