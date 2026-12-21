use futures::{StreamExt, stream::FusedStream};
use notulist_dictation_proxy::{EngineState, followed_engine_state};

use crate::{
    PushedSource, Source,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
    voice_dictation_input::notulist_followed_deliveries,
};

#[derive(Debug, Clone, PartialEq)]
pub struct NotulistEngine {
    pub engine: EngineState,
}

impl Source for NotulistEngine {
    type SourceError = BusReadError;
    type SourceInputs = SessionBus;

    const NAME: &'static str = "Speech model";
}

impl PushedSource for NotulistEngine {
    fn pushed_values(
        session_bus: SessionBus,
    ) -> impl FusedStream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        notulist_followed_deliveries(
            session_bus,
            |proxy| async move { Ok(followed_engine_state(&proxy).await) },
            |engine| NotulistEngine { engine },
        )
        .fuse()
    }
}
