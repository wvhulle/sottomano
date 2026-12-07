use futures::{Stream, StreamExt};

use crate::{
    SnapshotFetch, SnapshotSource,
    delivery_cadence_drivers::DeliveryCadence,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, InterfaceOffer, SessionBus},
    voice_dictation_input::notulist_interface_offers,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotulistInterfaceMismatch {
    pub expected_interface: String,
    pub offered_versions: Vec<String>,
}

impl SnapshotSource for NotulistInterfaceMismatch {
    type Error = BusReadError;
    type StreamInputs = SessionBus;

    const NAME: &'static str = "Interface mismatch";

    fn snapshot_stream(session_bus: SessionBus) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        notulist_interface_offers(session_bus.connection).map(|offer| match offer {
            Some(Ok(InterfaceOffer::OtherVersionsOffered {
                expected_interface,
                offered_versions,
            })) => Ok(NotulistInterfaceMismatch {
                expected_interface,
                offered_versions,
            }),
            Some(Ok(InterfaceOffer::ExpectedInterfaceOffered) | Err(_)) | None => {
                Err(BusReadError::Absent)
            }
        })
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::LivePush
    }
}
