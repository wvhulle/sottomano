use std::time::Duration;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct MenusConfig {
    pub scroll_fade_rows: f32,
    pub hint_trigger: MenuHintTrigger,
    #[serde(with = "crate::friendly_duration")]
    pub recovery_highlight: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MenuHintTrigger {
    #[default]
    Hold,
    Tap,
}

impl Default for MenusConfig {
    fn default() -> Self {
        Self {
            scroll_fade_rows: 1.5,
            hint_trigger: MenuHintTrigger::default(),
            recovery_highlight: Duration::from_secs(30),
        }
    }
}
