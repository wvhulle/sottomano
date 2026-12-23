use futures::{Stream, StreamExt};
use protection_status_proxy::{OpenDetection, open_detection_changes};

use crate::{
    ReadCadence, Source,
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

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<OpenDetections, Self::SourceError>> + Send + 'static {
        let session_bus = self.session_bus;
        lazaret_followed_deliveries(session_bus, open_detection_changes, |detections| {
            OpenDetections { detections }
        })
        .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}
