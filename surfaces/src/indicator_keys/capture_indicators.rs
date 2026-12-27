use std::fmt::{Display, Formatter, Result as FmtResult};

use sottomano_system_readings::media_playback_audio::pipewire_audio::ProcessId;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CapturingAppKey {
    pub app_label: String,
    pub process: ProcessId,
}

impl Display for CapturingAppKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(&self.app_label)
    }
}
