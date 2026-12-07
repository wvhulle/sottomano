use chrono::{DateTime, Utc};
use futures::Stream;
use serde::Deserialize;

use crate::{
    SnapshotFetch, SnapshotSource,
    delivery_cadence_drivers::{DeliveryCadence, single_read_deliveries},
    system_protocol_clients::http_json_client::{self, HttpJsonClient},
};

const HUGGING_FACE_MODELS_API: &str = "https://huggingface.co/api/models";

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
pub struct ModelCardData {
    #[serde(default)]
    pub license: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HuggingFaceModelCard {
    #[serde(default)]
    pub likes: u64,
    #[serde(default, rename = "pipeline_tag")]
    pub pipeline_tag: String,
    #[serde(default, rename = "library_name")]
    pub library_name: String,
    pub last_modified: DateTime<Utc>,
    #[serde(default)]
    pub card_data: ModelCardData,
}

#[must_use]
pub fn model_card_url(repository: &str) -> String {
    format!("{HUGGING_FACE_MODELS_API}/{repository}")
}

impl SnapshotSource for HuggingFaceModelCard {
    type Error = http_json_client::Error;
    type StreamInputs = String;

    const NAME: &'static str = "On Hugging Face";

    fn snapshot_stream(repository: String) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        single_read_deliveries(async move {
            HttpJsonClient::default()
                .get_json(&model_card_url(&repository), &[])
                .await
        })
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::SingleRead
    }
}
