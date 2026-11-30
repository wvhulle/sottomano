use sottomano_desktop_sources::desktop_notifications::{
    notification_data::NotificationProgress, spec_hints::SoundRequest,
};
use sottomano_toml_config::{event_sounds::EventSound, severity::Severity};

use crate::notification_toasts::toast_body::ToastBody;

#[derive(Debug, Clone, PartialEq)]
pub struct SeverityToast {
    pub minimum_severity: Severity,
    pub summary_text: &'static str,
    pub body: ToastBody,
    pub progress: NotificationProgress,
    pub sound: SoundRequest,
}

impl SeverityToast {
    #[must_use]
    pub fn new(minimum_severity: Severity, summary_text: &'static str) -> Self {
        Self {
            minimum_severity,
            summary_text,
            body: ToastBody::Bodiless,
            progress: NotificationProgress::Unmeasured,
            sound: SoundRequest::Unspecified,
        }
    }

    #[must_use]
    pub fn with_body(self, body: impl Into<ToastBody>) -> Self {
        Self {
            body: body.into(),
            ..self
        }
    }

    #[must_use]
    pub fn with_progress(self, progress: NotificationProgress) -> Self {
        Self { progress, ..self }
    }

    #[must_use]
    pub fn with_sound(self, sound: &EventSound) -> Self {
        Self {
            sound: SoundRequest::from(sound),
            ..self
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum StateToast {
    NeverNotify,
    NotifyFromSeverity(SeverityToast),
}

impl From<SeverityToast> for StateToast {
    fn from(severity_toast: SeverityToast) -> Self {
        StateToast::NotifyFromSeverity(severity_toast)
    }
}
