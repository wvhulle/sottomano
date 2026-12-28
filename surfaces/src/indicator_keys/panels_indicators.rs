use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

use super::layer_appearance_indicators::LayerIndicatorKey;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PanelsIndicatorKey {
    Layer(LayerIndicatorKey),
    FloatOffset,
    DisconnectedGroups,
    StayExpanded,
}

impl PanelsIndicatorKey {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            PanelsIndicatorKey::Layer(layer_key) => layer_key.title(),
            PanelsIndicatorKey::FloatOffset => "Float offset",
            PanelsIndicatorKey::DisconnectedGroups => "Disconnected groups",
            PanelsIndicatorKey::StayExpanded => "Stay expanded",
        }
    }
}

impl Display for PanelsIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(self.title())
    }
}

impl From<LayerIndicatorKey> for PanelsIndicatorKey {
    fn from(layer_key: LayerIndicatorKey) -> Self {
        PanelsIndicatorKey::Layer(layer_key)
    }
}
