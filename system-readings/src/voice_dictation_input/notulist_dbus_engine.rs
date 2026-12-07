use futures::Stream;
use notulist_client::{EngineState, followed_engine_state};

use crate::{
    SnapshotFetch, SnapshotSource,
    delivery_cadence_drivers::DeliveryCadence,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
    voice_dictation_input::notulist_followed_deliveries,
};

#[derive(Debug, Clone, PartialEq)]
pub struct NotulistEngine {
    pub engine: EngineState,
}

impl SnapshotSource for NotulistEngine {
    type Error = BusReadError;
    type StreamInputs = SessionBus;

    const NAME: &'static str = "Speech model";

    fn snapshot_stream(session_bus: SessionBus) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        notulist_followed_deliveries(
            session_bus,
            |session| async move { followed_engine_state(&session).await },
            |engine| NotulistEngine { engine },
        )
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::LivePush
    }
}
