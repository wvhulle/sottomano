use futures::Stream;
use serde::Deserialize;

use super::steam_log_lines::SteamAppId;
use crate::{
    ReadCadence, ReadOnceSource, Source,
    source_loops::read_once_loop,
    system_protocol_clients::http_json_client::{self, HttpJsonClient},
};

const PROTONDB_SUMMARIES_API: &str = "https://www.protondb.com/api/v1/reports/summaries";
const NOT_FOUND_STATUS: u16 = 404;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProtonDbTier {
    Platinum,
    Gold,
    Silver,
    Bronze,
    Borked,
    Pending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReportConfidence {
    Strong,
    Good,
    Moderate,
    Low,
    Inadequate,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProtonDbSummary {
    pub tier: ProtonDbTier,
    pub best_reported_tier: ProtonDbTier,
    pub trending_tier: ProtonDbTier,
    pub confidence: ReportConfidence,
    pub score: f64,
    pub total: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ProtonDbCompatibility {
    Rated(ProtonDbSummary),
    Unreported,
}

#[must_use]
pub fn compatibility_summary_url(app_id: SteamAppId) -> String {
    format!("{PROTONDB_SUMMARIES_API}/{}.json", app_id.number)
}

#[must_use]
pub fn compatibility_page_url(app_id: SteamAppId) -> String {
    format!("https://www.protondb.com/app/{}", app_id.number)
}

async fn fetched_compatibility(
    app_id: SteamAppId,
) -> Result<ProtonDbCompatibility, http_json_client::Error> {
    let response = HttpJsonClient::default()
        .get(&compatibility_summary_url(app_id), &[])
        .await?;
    match response.status {
        200 => Ok(ProtonDbCompatibility::Rated(http_json_client::decode(
            response.body,
        )?)),
        NOT_FOUND_STATUS => Ok(ProtonDbCompatibility::Unreported),
        status => Err(http_json_client::Error::status(status, response.body)),
    }
}

#[derive(Debug, Clone, Hash)]
pub struct ProtonDbCompatibilitySource {
    pub steam_app_id: SteamAppId,
}

impl Source for ProtonDbCompatibilitySource {
    type Value = ProtonDbCompatibility;
    type SourceError = http_json_client::Error;

    const NAME: &'static str = "On ProtonDB";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        read_once_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::ReadOnce
    }
}

impl ReadOnceSource for ProtonDbCompatibilitySource {
    async fn read_once(&self) -> Result<ProtonDbCompatibility, Self::SourceError> {
        let steam_app_id = &self.steam_app_id;
        let app_id: SteamAppId = *steam_app_id;
        (fetched_compatibility(app_id)).await
    }
}
