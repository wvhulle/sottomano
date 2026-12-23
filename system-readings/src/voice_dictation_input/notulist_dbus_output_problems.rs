use futures::{StreamExt, stream::FusedStream};
use notulist_dictation_proxy::{OutputProblem, followed_output_problems};

use crate::{
    PushedSource, Source,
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
}

impl PushedSource for NotulistOutputProblemsSource {
    fn pushed_values(
        self,
    ) -> impl FusedStream<Item = Result<NotulistOutputProblems, Self::SourceError>> + Send + 'static
    {
        let session_bus = self.session_bus;
        notulist_followed_deliveries(
            session_bus,
            |proxy| async move { Ok(followed_output_problems(&proxy).await) },
            |problems| NotulistOutputProblems { problems },
        )
        .fuse()
    }
}
