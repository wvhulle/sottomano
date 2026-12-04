use iced::{
    Color, Element, Theme,
    widget::{container, progress_bar, stack},
};

use crate::theming::{
    ThemedColor, background_strong_color, pill_corners, secondary_text_color, unlit_track_outline,
};

pub struct FillGauge<'view> {
    fill_fraction: f32,
    live_fraction: f32,
    height: f32,
    accent_width: f32,
    outline_width: f32,
    live_color: ThemedColor<'view>,
}

impl<'view> FillGauge<'view> {
    #[must_use]
    pub fn new(
        fill_fraction: f32,
        live_color: impl Fn(&Theme) -> Color + 'view,
        height: f32,
        accent_width: f32,
        outline_width: f32,
    ) -> Self {
        Self {
            fill_fraction,
            live_fraction: fill_fraction,
            height,
            accent_width,
            outline_width,
            live_color: Box::new(live_color),
        }
    }

    #[must_use]
    pub fn live(mut self, live_fraction: f32) -> Self {
        self.live_fraction = live_fraction;
        self
    }
}

fn vertical_bar<'view, Message: 'view>(
    height: f32,
    girth: f32,
    reach: f32,
    track_color: impl Fn(&Theme) -> Color + 'view,
    bar_color: impl Fn(&Theme) -> Color + 'view,
) -> Element<'view, Message> {
    progress_bar(0.0..=1.0, reach)
        .vertical()
        .length(height)
        .girth(girth)
        .style(move |theme: &Theme| progress_bar::Style {
            background: track_color(theme).into(),
            bar: bar_color(theme).into(),
            border: pill_corners(girth),
        })
        .into()
}

impl<'view, Message: 'view> From<FillGauge<'view>> for Element<'view, Message> {
    fn from(gauge: FillGauge<'view>) -> Self {
        let FillGauge {
            fill_fraction,
            live_fraction,
            height,
            accent_width,
            outline_width,
            live_color,
        } = gauge;
        let outlined_girth = accent_width + 2.0 * outline_width;
        let inner_height = height - 2.0 * outline_width;
        container(stack![
            vertical_bar(
                inner_height,
                accent_width,
                fill_fraction,
                background_strong_color,
                secondary_text_color,
            ),
            vertical_bar(
                inner_height,
                accent_width,
                live_fraction.min(fill_fraction),
                |_: &Theme| Color::TRANSPARENT,
                move |theme: &Theme| live_color(theme),
            ),
        ])
        .padding(outline_width)
        .style(move |theme: &Theme| container::Style {
            border: unlit_track_outline(theme, outline_width)
                .rounded(pill_corners(outlined_girth).radius),
            ..container::Style::default()
        })
        .into()
    }
}
