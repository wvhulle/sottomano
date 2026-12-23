use futures::{Stream, StreamExt};
use notulist_dictation_proxy::{OutputProblem, followed_output_problems};

use crate::{
    ReadCadence, Source,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
    voice_dictation_input::notulist_followed_deliveries,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotulistOutputProblems {
    pub problems: Vec<OutputProblem>,
}

#[derive(Debug, Clone, Hash)]
pub struct NotulistOutputProblemsSource {
    pub session_bus: SessionBus,
}

impl Source for NotulistOutputProblemsSource {
    type Value = NotulistOutputProblems;
    type SourceError = BusReadError;

    const NAME: &'static str = "Typing output";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<NotulistOutputProblems, Self::SourceError>> + Send + 'static
    {
        let session_bus = self.session_bus;
        notulist_followed_deliveries(
            session_bus,
            |proxy| async move { Ok(followed_output_problems(&proxy).await) },
            |problems| NotulistOutputProblems { problems },
        )
        .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}
