use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LayerIndicatorKey {
    Opacity,
    CornerRadius,
    BlurBackground,
    DropShadow,
    ShadowSoftness,
    ShadowOpacity,
    Outline,
    OutlineOpacity,
}

impl LayerIndicatorKey {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            LayerIndicatorKey::Opacity => "Opacity",
            LayerIndicatorKey::CornerRadius => "Corner radius",
            LayerIndicatorKey::BlurBackground => "Blur background",
            LayerIndicatorKey::DropShadow => "Drop shadow",
            LayerIndicatorKey::ShadowSoftness => "Drop shadow softness",
            LayerIndicatorKey::ShadowOpacity => "Drop shadow opacity",
            LayerIndicatorKey::Outline => "Outline",
            LayerIndicatorKey::OutlineOpacity => "Outline opacity",
        }
    }
}

impl Display for LayerIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(self.title())
    }
}
