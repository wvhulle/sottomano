mod live_fill;
mod recorded_fill;

use iced::{Color, Element, Theme, widget::stack};

use self::{live_fill::LiveFill, recorded_fill::RecordedFill};
pub struct FillGauge {
    fill_fraction: f32,
    live_fraction: f32,
    height: f32,
    girth: f32,
    live_color: fn(&Theme) -> Color,
}

impl FillGauge {
    #[must_use]
    pub fn new(
        fill_fraction: f32,
        live_color: fn(&Theme) -> Color,
        height: f32,
        girth: f32,
    ) -> Self {
        Self {
            fill_fraction,
            live_fraction: fill_fraction,
            height,
            girth,
            live_color,
        }
    }

    #[must_use]
    pub fn live(mut self, live_fraction: f32) -> Self {
        self.live_fraction = live_fraction;
        self
    }
}

impl<'view, Message: 'view> From<FillGauge> for Element<'view, Message> {
    fn from(gauge: FillGauge) -> Self {
        let recorded = RecordedFill {
            reach: gauge.fill_fraction,
            height: gauge.height,
            girth: gauge.girth,
        };
        let live = LiveFill {
            reach: gauge.live_fraction.min(gauge.fill_fraction),
            height: gauge.height,
            girth: gauge.girth,
            color: gauge.live_color,
        };
        stack![recorded, live].into()
    }
}
