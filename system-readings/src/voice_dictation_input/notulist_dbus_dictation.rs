use futures::Stream;
use notulist_client::{DictationPhase, followed_dictation_phases};

use crate::{
    SnapshotFetch, SnapshotSource,
    delivery_cadence_drivers::DeliveryCadence,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
    voice_dictation_input::notulist_followed_deliveries,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotulistDictation {
    pub phase: DictationPhase,
}

impl SnapshotSource for NotulistDictation {
    type Error = BusReadError;
    type StreamInputs = SessionBus;

    const NAME: &'static str = "Dictation";

    fn snapshot_stream(session_bus: SessionBus) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        notulist_followed_deliveries(
            session_bus,
            |session| async move { followed_dictation_phases(&session).await },
            |phase| NotulistDictation { phase },
        )
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::LivePush
    }
}
