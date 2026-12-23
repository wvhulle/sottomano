use futures::{Stream, StreamExt};
use notulist_dictation_proxy::{EngineState, followed_engine_state};

use crate::{
    ReadCadence, Source,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
    voice_dictation_input::notulist_followed_deliveries,
};

#[derive(Debug, Clone, PartialEq)]
pub struct NotulistEngine {
    pub engine: EngineState,
}

#[derive(Debug, Clone, Hash)]
pub struct NotulistEngineSource {
    pub session_bus: SessionBus,
}

impl Source for NotulistEngineSource {
    type Value = NotulistEngine;
    type SourceError = BusReadError;

    const NAME: &'static str = "Speech model";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<NotulistEngine, Self::SourceError>> + Send + 'static {
        let session_bus = self.session_bus;
        notulist_followed_deliveries(
            session_bus,
            |proxy| async move { Ok(followed_engine_state(&proxy).await) },
            |engine| NotulistEngine { engine },
        )
        .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}
