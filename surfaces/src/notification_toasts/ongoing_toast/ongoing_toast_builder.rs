use std::{borrow::Cow, time::SystemTime};

use sottomano_system_readings::desktop_notifications::{
    notification_data::NotificationProgress, spec_hints::SoundRequest,
};
use sottomano_toml_config::severity::Severity;

use super::{OngoingKey, OngoingToast, OngoingToastActionButton, ToastIndicatorControls};
use crate::notification_toasts::toast_body::ToastBody;

impl<Message> OngoingToast<Message> {
    #[must_use]
    pub fn new(
        widget_name: Cow<'static, str>,
        key: OngoingKey,
        severity: Severity,
        summary_text: Cow<'static, str>,
        since: SystemTime,
        on_body_clicked: Message,
    ) -> Self {
        Self {
            widget_name,
            key,
            severity,
            summary_text,
            body: ToastBody::Bodiless,
            progress: NotificationProgress::Unmeasured,
            sound: SoundRequest::Unspecified,
            since,
            on_body_clicked,
            action_buttons: Vec::new(),
            indicator_controls: ToastIndicatorControls::Uncontrolled,
        }
    }

    #[must_use]
    pub fn with_indicator_controls(self, indicator_controls: ToastIndicatorControls) -> Self {
        Self {
            indicator_controls,
            ..self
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
    pub fn with_sound_request(self, sound: SoundRequest) -> Self {
        Self { sound, ..self }
    }

    #[must_use]
    pub fn with_action_button(mut self, button: OngoingToastActionButton<Message>) -> Self {
        self.action_buttons.push(button);
        self
    }
}
