use futures::Stream;
use notulist_client::{PipelineActivity, followed_pipeline_activity};

use crate::{
    SnapshotDelivery, SnapshotSource,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
    voice_dictation_input::notulist_followed_deliveries,
};

#[derive(Debug, Clone, PartialEq)]
pub struct NotulistPipeline {
    pub activity: PipelineActivity,
}

impl SnapshotSource for NotulistPipeline {
    type Error = BusReadError;
    type StreamInputs = SessionBus;

    const NAME: &'static str = "Pipeline";

    fn delivery_stream(
        session_bus: SessionBus,
    ) -> impl Stream<Item = SnapshotDelivery<Self>> + Send {
        notulist_followed_deliveries(
            session_bus,
            |session| async move { followed_pipeline_activity(&session).await },
            |activity| NotulistPipeline { activity },
        )
    }
}
