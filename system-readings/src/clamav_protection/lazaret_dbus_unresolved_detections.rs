use futures::{StreamExt, stream::FusedStream};
use protection_status_proxy::unresolved_detection_changes;

use crate::{
    PushedSource, Source,
    clamav_protection::lazaret_followed_deliveries,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnresolvedDetections {
    pub detection_count: u64,
}

impl Source for UnresolvedDetections {
    type SourceError = BusReadError;
    type SourceInputs = SessionBus;

    const NAME: &'static str = "Unresolved detections";
}

impl PushedSource for UnresolvedDetections {
    fn pushed_values(
        session_bus: SessionBus,
    ) -> impl FusedStream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        lazaret_followed_deliveries(
            session_bus,
            unresolved_detection_changes,
            |detection_count| UnresolvedDetections { detection_count },
        )
        .fuse()
    }
}
