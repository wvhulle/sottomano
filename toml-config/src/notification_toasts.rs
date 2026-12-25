use std::{collections::BTreeMap, time::Duration};

use serde::{Deserialize, Serialize};

use crate::{
    event_sounds::EventSound,
    notification_categories::NotificationCategory,
    percentage::Percentage,
    screen_edges::{HEdge, VEdge},
    severity::Severity,
};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct NotificationToastsConfig {
    pub placement: ToastPlacementConfig,
    pub lifetime: ToastLifetimeConfig,
    pub card: ToastCardConfig,
    pub while_typing: WhileTypingConfig,
    pub sound_theme: String,
    pub category_sounds: BTreeMap<NotificationCategory, EventSound>,
}

impl Default for NotificationToastsConfig {
    fn default() -> Self {
        Self {
            placement: ToastPlacementConfig::default(),
            lifetime: ToastLifetimeConfig::default(),
            card: ToastCardConfig::default(),
            while_typing: WhileTypingConfig::default(),
            sound_theme: "ocean".to_owned(),
            category_sounds: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ToastCardConfig {
    #[serde(with = "crate::friendly_duration")]
    pub appear: Duration,
    #[serde(with = "crate::friendly_duration")]
    pub dismiss_fade: Duration,
    #[serde(with = "crate::friendly_duration")]
    pub expire_fade: Duration,
}

impl Default for ToastCardConfig {
    fn default() -> Self {
        Self {
            appear: Duration::from_millis(90),
            dismiss_fade: Duration::from_millis(140),
            expire_fade: Duration::from_millis(220),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct WhileTypingConfig {
    #[serde(with = "crate::friendly_duration")]
    pub idle_delay: Duration,
    pub background_opacity: Percentage,
}

impl Default for WhileTypingConfig {
    fn default() -> Self {
        Self {
            idle_delay: Duration::from_millis(750),
            background_opacity: Percentage::known(50),
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FallbackCorner {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl FallbackCorner {
    #[must_use]
    pub const fn vertical_edge(self) -> VEdge {
        match self {
            Self::TopLeft | Self::TopCenter | Self::TopRight => VEdge::Top,
            Self::BottomLeft | Self::BottomCenter | Self::BottomRight => VEdge::Bottom,
        }
    }

    #[must_use]
    pub const fn horizontal_edge(self) -> HEdge {
        match self {
            Self::TopLeft | Self::BottomLeft => HEdge::Left,
            Self::TopCenter | Self::BottomCenter => HEdge::Center,
            Self::TopRight | Self::BottomRight => HEdge::Right,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ToastPlacementConfig {
    pub fallback_corner: FallbackCorner,
}

impl Default for ToastPlacementConfig {
    fn default() -> Self {
        Self {
            fallback_corner: FallbackCorner::BottomRight,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
#[allow(clippy::struct_field_names)]
pub struct ToastLifetimeConfig {
    #[serde(with = "crate::friendly_duration")]
    pub quiet_severity_timeout: Duration,
    #[serde(with = "crate::friendly_duration")]
    pub normal_severity_timeout: Duration,
    #[serde(with = "crate::friendly_duration")]
    pub critical_severity_timeout: Duration,
    #[serde(with = "crate::friendly_duration")]
    pub level_change_timeout: Duration,
}

impl Default for ToastLifetimeConfig {
    fn default() -> Self {
        Self {
            quiet_severity_timeout: Duration::from_secs(12),
            normal_severity_timeout: Duration::from_secs(20),
            critical_severity_timeout: Duration::ZERO,
            level_change_timeout: Duration::from_millis(1500),
        }
    }
}

impl ToastLifetimeConfig {
    #[must_use]
    pub fn default_timeout_for(&self, severity: Severity) -> Option<Duration> {
        let configured = match severity {
            Severity::Quiet => self.quiet_severity_timeout,
            Severity::Normal | Severity::Good | Severity::Warning => self.normal_severity_timeout,
            Severity::Critical => self.critical_severity_timeout,
        };
        (!configured.is_zero()).then_some(configured)
    }
}
