use futures::Stream;
use notulist_client::{OutputProblem, followed_output_problems};

use crate::{
    SnapshotFetch, SnapshotSource,
    delivery_cadence_drivers::DeliveryCadence,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
    voice_dictation_input::notulist_followed_deliveries,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotulistOutputProblems {
    pub problems: Vec<OutputProblem>,
}

impl SnapshotSource for NotulistOutputProblems {
    type Error = BusReadError;
    type StreamInputs = SessionBus;

    const NAME: &'static str = "Typing output";

    fn snapshot_stream(session_bus: SessionBus) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        notulist_followed_deliveries(
            session_bus,
            |session| async move { followed_output_problems(&session).await },
            |problems| NotulistOutputProblems { problems },
        )
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::LivePush
    }
}
