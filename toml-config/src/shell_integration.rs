use std::time::Duration;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ShellIntegrationConfig {
    #[serde(with = "crate::friendly_duration")]
    pub command_toast_threshold: Duration,
    pub quiet_commands: Vec<String>,
}

impl Default for ShellIntegrationConfig {
    fn default() -> Self {
        Self {
            command_toast_threshold: Duration::from_secs(10),
            quiet_commands: [
                "top", "htop", "btop", "watch", "vim", "nvim", "nano", "less", "man", "ssh",
                "zellij", "hx", "lazygit",
            ]
            .map(String::from)
            .to_vec(),
        }
    }
}
