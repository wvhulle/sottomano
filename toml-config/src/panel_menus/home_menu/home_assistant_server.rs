use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, PartialEq, Eq, Hash, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct HomeAssistantServerConfig {
    pub server_url: String,
    pub label: String,
}

impl Default for HomeAssistantServerConfig {
    fn default() -> Self {
        Self {
            server_url: String::new(),
            label: "sottomano".to_owned(),
        }
    }
}

impl HomeAssistantServerConfig {
    #[must_use]
    pub fn configured_server_url(&self) -> Option<&str> {
        Some(self.server_url.trim().trim_end_matches('/')).filter(|trimmed| !trimmed.is_empty())
    }
}
