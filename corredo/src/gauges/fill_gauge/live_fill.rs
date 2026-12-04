use iced::{Color, Element, Theme, widget::progress_bar};

use crate::theming::{ThemedColor, pill_corners};

pub(super) struct LiveFill<'view> {
    pub(super) reach: f32,
    pub(super) height: f32,
    pub(super) girth: f32,
    pub(super) color: ThemedColor<'view>,
}

impl<'view, Message: 'view> From<LiveFill<'view>> for Element<'view, Message> {
    fn from(live: LiveFill<'view>) -> Self {
        let girth = live.girth;
        let color = live.color;
        progress_bar(0.0..=1.0, live.reach)
            .vertical()
            .length(live.height)
            .girth(girth)
            .style(move |theme: &Theme| progress_bar::Style {
                background: Color::TRANSPARENT.into(),
                bar: color(theme).into(),
                border: pill_corners(girth),
            })
            .into()
    }
}
