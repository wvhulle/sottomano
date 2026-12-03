use sottomano_toml_config::severity::Severity;

use crate::{
    background_runtime::sqlite_singleton_flag::{SingletonFlag, SingletonFlagState},
    shell_theme::indicator_state::{Activity, IndicatorState},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertSound {
    Audible,
    Silent,
}

impl AlertSound {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            AlertSound::Audible => AlertSound::Silent,
            AlertSound::Silent => AlertSound::Audible,
        }
    }
}

impl SingletonFlagState for AlertSound {
    const STORED_FLAG: SingletonFlag = SingletonFlag::NotificationSound;
    const STORED_AS_SET: Self = AlertSound::Audible;
    const STORED_AS_CLEARED: Self = AlertSound::Silent;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastArrangement {
    BesideSender,
    ScreenCorner,
}

impl ToastArrangement {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            ToastArrangement::BesideSender => ToastArrangement::ScreenCorner,
            ToastArrangement::ScreenCorner => ToastArrangement::BesideSender,
        }
    }
}

impl SingletonFlagState for ToastArrangement {
    const STORED_FLAG: SingletonFlag = SingletonFlag::ToastSpatialLayout;
    const STORED_AS_SET: Self = ToastArrangement::BesideSender;
    const STORED_AS_CLEARED: Self = ToastArrangement::ScreenCorner;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuietPhase {
    Active,
    Inactive,
}

impl QuietPhase {
    #[must_use]
    pub const fn opposite(self) -> Self {
        match self {
            QuietPhase::Active => QuietPhase::Inactive,
            QuietPhase::Inactive => QuietPhase::Active,
        }
    }
}

impl From<QuietPhase> for IndicatorState {
    fn from(quiet_phase: QuietPhase) -> Self {
        match quiet_phase {
            QuietPhase::Active => IndicatorState {
                activity: Activity::On,
                severity: Severity::Normal,
            },
            QuietPhase::Inactive => IndicatorState {
                activity: Activity::Off,
                severity: Severity::Normal,
            },
        }
    }
}
