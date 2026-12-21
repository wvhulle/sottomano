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

impl Source for NotulistOutputProblems {
    type SourceError = BusReadError;
    type SourceInputs = SessionBus;

    const NAME: &'static str = "Typing output";
}

impl PushedSource for NotulistOutputProblems {
    fn pushed_values(
        session_bus: SessionBus,
    ) -> impl FusedStream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        notulist_followed_deliveries(
            session_bus,
            |proxy| async move { Ok(followed_output_problems(&proxy).await) },
            |problems| NotulistOutputProblems { problems },
        )
        .fuse()
    }
}
