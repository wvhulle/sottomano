use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

use super::layer_appearance_indicators::LayerIndicatorKey;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum NotificationPopupIndicatorKey {
    Layer(LayerIndicatorKey),
    ToastLayout,
}

impl NotificationPopupIndicatorKey {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            NotificationPopupIndicatorKey::Layer(layer_key) => layer_key.title(),
            NotificationPopupIndicatorKey::ToastLayout => "Toast spatial layout",
        }
    }
}

impl Display for NotificationPopupIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(self.title())
    }
}

impl From<LayerIndicatorKey> for NotificationPopupIndicatorKey {
    fn from(layer_key: LayerIndicatorKey) -> Self {
        NotificationPopupIndicatorKey::Layer(layer_key)
    }
}
