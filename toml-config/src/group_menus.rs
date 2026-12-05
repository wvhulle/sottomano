use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct GroupMenusConfig {
    pub scroll_fade_rows: f32,
}

impl Default for GroupMenusConfig {
    fn default() -> Self {
        Self {
            scroll_fade_rows: 1.5,
        }
    }
}
