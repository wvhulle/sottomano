use std::{
    collections::HashMap,
    time::{Duration, SystemTime},
};

use chrono::DateTime;
use serde::Deserialize;

use crate::system_protocol_clients::http_json_client::{self, HttpJsonClient};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(super) struct AgentVarz {
    #[serde(default)]
    pub running: HashMap<String, RunningWorkflow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(super) struct RunningWorkflow {
    pub repository: String,
    pub pipeline_number: String,
    pipeline_started: String,
    pipeline_timeout: u64,
}

impl RunningWorkflow {
    pub fn started_at(&self) -> SystemTime {
        DateTime::parse_from_rfc3339(&self.pipeline_started)
            .map_or_else(|_| SystemTime::now(), SystemTime::from)
    }

    pub fn deadline(&self) -> SystemTime {
        self.started_at() + Duration::from_nanos(self.pipeline_timeout)
    }
}

pub(super) async fn fetch_agent_varz(
    http_client: &HttpJsonClient,
    varz_url: &str,
) -> Result<AgentVarz, http_json_client::Error> {
    http_client.get_json::<AgentVarz>(varz_url, &[]).await
}
