use iced::Task;
use sottomano_system_readings::desktop_notifications::{
    spec_categories::NotificationCategory, spec_hints::SoundRequest,
};
use sottomano_toml_config::event_sounds::EventSound;

use crate::{
    glyph_icons::icon_glyph::IconGlyph,
    group_indicators::{
        indicator_group_identity::IndicatorGroupFamily,
        indicator_group_interaction::IndicatorGroupInteraction,
    },
    notification_toasts::toast_body::ToastBody,
};

#[derive(Debug, Clone)]
pub struct ShellNotice {
    pub family: IndicatorGroupFamily,
    pub glyph: IconGlyph,
    pub summary_text: &'static str,
    pub body: ToastBody,
    pub category: NotificationCategory,
    pub sound: SoundRequest,
    pub on_body_clicked: IndicatorGroupInteraction,
}

impl ShellNotice {
    #[must_use]
    pub fn new(
        family: IndicatorGroupFamily,
        glyph: IconGlyph,
        summary_text: &'static str,
        category: NotificationCategory,
        on_body_clicked: impl Into<IndicatorGroupInteraction>,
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

pub struct GroupUpdate<Message> {
    pub task: Task<Message>,
    pub notices: Vec<ShellNotice>,
}

impl<Message> From<Task<Message>> for GroupUpdate<Message> {
    fn from(task: Task<Message>) -> Self {
        Self {
            task,
            notices: Vec::new(),
        }
    }
}

impl<Message> GroupUpdate<Message> {
    #[must_use]
    pub fn with_notices(self, notices: impl IntoIterator<Item = ShellNotice>) -> Self {
        Self {
            notices: self.notices.into_iter().chain(notices).collect(),
            ..self
        }
    }
}
