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

#[derive(Debug, Clone, Hash)]
pub struct OpenDetectionsSource {
    pub session_bus: SessionBus,
}

impl Source for OpenDetectionsSource {
    type Value = OpenDetections;
    type SourceError = BusReadError;

    const NAME: &'static str = "Unresolved detections";
}

impl PushedSource for OpenDetectionsSource {
    fn pushed_values(
        self,
    ) -> impl FusedStream<Item = Result<OpenDetections, Self::SourceError>> + Send + 'static {
        let session_bus = self.session_bus;
        lazaret_followed_deliveries(session_bus, open_detection_changes, |detections| {
            OpenDetections { detections }
        })
        .fuse()
    }
}
