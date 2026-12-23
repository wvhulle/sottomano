use std::convert::identity;

use futures::{StreamExt, stream::FusedStream};
use protection_status_proxy::{UpdaterState, updater_state_changes};

use crate::{
    PushedSource, Source,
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
}

impl PushedSource for UpdaterStateSource {
    fn pushed_values(
        self,
    ) -> impl FusedStream<Item = Result<UpdaterState, Self::SourceError>> + Send + 'static {
        let session_bus = self.session_bus;
        lazaret_followed_deliveries(session_bus, updater_state_changes, identity).fuse()
    }
}
