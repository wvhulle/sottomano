use std::{num::NonZeroUsize, time::Duration};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct HoverCardsConfig {
    #[serde(with = "crate::friendly_duration")]
    pub pointer_delay: Duration,
    pub maximum_table_rows: NonZeroUsize,
    #[serde(with = "crate::friendly_duration")]
    pub copy_flash_duration: Duration,
}

impl Default for HoverCardsConfig {
    fn default() -> Self {
        Self {
            pointer_delay: Duration::from_millis(200),
            maximum_table_rows: NonZeroUsize::new(10).expect("ten is not zero"),
            copy_flash_duration: Duration::from_millis(700),
        }
    }
}
