use chrono::{DateTime, Utc};
use serde::Deserialize;

use crate::{
    ReadOnceSource, Source,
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

#[derive(Debug, Clone, Hash)]
pub struct HuggingFaceModelCardSource {
    pub repository: String,
}

impl Source for HuggingFaceModelCardSource {
    type Value = HuggingFaceModelCard;
    type SourceError = http_json_client::Error;

    const NAME: &'static str = "On Hugging Face";
}

impl ReadOnceSource for HuggingFaceModelCardSource {
    async fn read_once(&self) -> Result<HuggingFaceModelCard, Self::SourceError> {
        let repository = self.repository.clone();
        (async move {
            HttpJsonClient::default()
                .get_json(&model_card_url(&repository), &[])
                .await
        })
        .await
    }
}
