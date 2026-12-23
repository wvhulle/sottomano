use futures::{Stream, StreamExt};
use notulist_dictation_proxy::{PipelineActivity, followed_pipeline_activity};

use crate::{
    ReadCadence, Source,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
    voice_dictation_input::notulist_followed_deliveries,
};

#[derive(Debug, Clone, PartialEq)]
pub struct NotulistPipeline {
    pub activity: PipelineActivity,
}

#[derive(Debug, Clone, Hash)]
pub struct NotulistPipelineSource {
    pub session_bus: SessionBus,
}

impl Source for NotulistPipelineSource {
    type Value = NotulistPipeline;
    type SourceError = BusReadError;

    const NAME: &'static str = "Pipeline";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<NotulistPipeline, Self::SourceError>> + Send + 'static {
        let session_bus = self.session_bus;
        notulist_followed_deliveries(
            session_bus,
            |proxy| async move { followed_pipeline_activity(&proxy).await },
            |activity| NotulistPipeline { activity },
        )
        .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}
