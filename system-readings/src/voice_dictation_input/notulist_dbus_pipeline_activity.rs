use futures::Stream;
use notulist_client::{PipelineActivity, followed_pipeline_activity};

use crate::{
    PushedSource, Source,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
    voice_dictation_input::notulist_followed_deliveries,
};

#[derive(Debug, Clone, PartialEq)]
pub struct NotulistPipeline {
    pub activity: PipelineActivity,
}

impl Source for NotulistPipeline {
    type SourceError = BusReadError;
    type SourceInputs = SessionBus;

    const NAME: &'static str = "Pipeline";
}

impl PushedSource for NotulistPipeline {
    fn pushed_values(
        session_bus: SessionBus,
    ) -> impl Stream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        notulist_followed_deliveries(
            session_bus,
            |session| async move { followed_pipeline_activity(&session).await },
            |activity| NotulistPipeline { activity },
        )
    }
}
