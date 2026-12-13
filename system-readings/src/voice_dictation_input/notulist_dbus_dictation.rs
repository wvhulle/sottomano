use futures::Stream;
use notulist_client::{DictationPhase, followed_dictation_phases};

use crate::{
    PushedSource, Source,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
    voice_dictation_input::notulist_followed_deliveries,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotulistDictation {
    pub phase: DictationPhase,
}

impl Source for NotulistDictation {
    type SourceError = BusReadError;
    type SourceInputs = SessionBus;

    const NAME: &'static str = "Dictation";
}

impl PushedSource for NotulistDictation {
    fn pushed_values(
        session_bus: SessionBus,
    ) -> impl Stream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        notulist_followed_deliveries(
            session_bus,
            |session| async move { followed_dictation_phases(&session).await },
            |phase| NotulistDictation { phase },
        )
    }
}
