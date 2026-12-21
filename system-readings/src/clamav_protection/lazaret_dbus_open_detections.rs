use futures::{StreamExt, stream::FusedStream};
use protection_status_proxy::{OpenDetection, open_detection_changes};

use crate::{
    PushedSource, Source,
    clamav_protection::lazaret_followed_deliveries,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenDetections {
    pub detections: Vec<OpenDetection>,
}

impl Source for OpenDetections {
    type SourceError = BusReadError;
    type SourceInputs = SessionBus;

    const NAME: &'static str = "Unresolved detections";
}

impl PushedSource for OpenDetections {
    fn pushed_values(
        session_bus: SessionBus,
    ) -> impl FusedStream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        lazaret_followed_deliveries(session_bus, open_detection_changes, |detections| {
            OpenDetections { detections }
        })
        .fuse()
    }
}
