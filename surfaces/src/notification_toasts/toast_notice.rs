use sottomano_system_readings::desktop_notifications::spec_hints::SoundRequest;
use sottomano_toml_config::{
    event_sounds::EventSound, notification_categories::NotificationCategory,
};

use crate::{
    glyph_icons::icon_glyph::IconGlyph, indicator_group_identity::IndicatorGroupFamily,
    notification_toasts::toast_body::ToastBody,
};

#[derive(Debug, Clone)]
pub struct ToastNotice<Interaction> {
    pub family: IndicatorGroupFamily,
    pub glyph: IconGlyph,
    pub summary_text: &'static str,
    pub body: ToastBody,
    pub category: NotificationCategory,
    pub sound: SoundRequest,
    pub on_body_clicked: Interaction,
}

impl<Interaction> ToastNotice<Interaction> {
    #[must_use]
    pub fn new(
        family: IndicatorGroupFamily,
        glyph: IconGlyph,
        summary_text: &'static str,
        category: NotificationCategory,
        on_body_clicked: impl Into<Interaction>,
    ) -> Self {
        Self {
            family,
            glyph,
            summary_text,
            body: ToastBody::Bodiless,
            category,
            sound: SoundRequest::Unspecified,
            on_body_clicked: on_body_clicked.into(),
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
    pub fn with_sound(self, sound: &EventSound) -> Self {
        Self {
            sound: SoundRequest::from(sound),
            ..self
        }
    }
}
