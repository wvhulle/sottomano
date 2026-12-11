pub mod home_assistant_server;

use serde::{Deserialize, Serialize};

use self::home_assistant_server::HomeAssistantServerConfig;

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct HomeMenuConfig {
    pub home_assistant: HomeAssistantServerConfig,
}
