use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct GroupMenusConfig {
    pub scroll_fade_rows: f32,
    pub hint_trigger: MenuHintTrigger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MenuHintTrigger {
    #[default]
    Hold,
    Tap,
}

impl Default for GroupMenusConfig {
    fn default() -> Self {
        Self {
            scroll_fade_rows: 1.5,
            hint_trigger: MenuHintTrigger::default(),
        }
    }
}
