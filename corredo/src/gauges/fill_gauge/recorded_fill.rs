use iced::{Element, Theme, widget::progress_bar};

use crate::theming::{background_strong_color, pill_corners, secondary_text_color};

pub(super) struct RecordedFill {
    pub(super) reach: f32,
    pub(super) height: f32,
    pub(super) girth: f32,
}

impl<'view, Message: 'view> From<RecordedFill> for Element<'view, Message> {
    fn from(recorded: RecordedFill) -> Self {
        let girth = recorded.girth;
        progress_bar(0.0..=1.0, recorded.reach)
            .vertical()
            .length(recorded.height)
            .girth(girth)
            .style(move |theme: &Theme| progress_bar::Style {
                background: background_strong_color(theme).into(),
                bar: secondary_text_color(theme).into(),
                border: pill_corners(girth),
            })
            .into()
    }
}
