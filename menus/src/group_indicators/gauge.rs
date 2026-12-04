use corredo::gauges::FillGauge;
use iced::Element;
use sottomano_surfaces::shell_theme::status_look::StatusLook;
use sottomano_toml_config::theme::line_widths::LineWidths;
use uom::{
    fmt::DisplayStyle::Abbreviation,
    si::{
        f64::Ratio,
        ratio::{percent, ratio},
    },
};

#[allow(clippy::cast_precision_loss)]
#[must_use]
pub fn percent_fill(whole_percent: i64) -> Ratio {
    Ratio::new::<percent>(whole_percent as f64)
}

#[must_use]
pub fn percent_text(fraction: Ratio) -> String {
    format!("{:.0}", fraction.into_format_args(percent, Abbreviation))
}

pub struct Gauge {
    fill: Ratio,
    look: StatusLook,
    height: f32,
    line_widths: LineWidths,
    live: Ratio,
}

impl Gauge {
    #[must_use]
    pub fn new(fill: Ratio, look: StatusLook, height: f32, line_widths: LineWidths) -> Self {
        Self {
            fill,
            look,
            height,
            line_widths,
            live: fill,
        }
    }

    #[must_use]
    pub fn live(mut self, live: Ratio) -> Self {
        self.live = live;
        self
    }
}

#[allow(clippy::cast_possible_truncation)]
fn bar_reach(fill: Ratio) -> f32 {
    fill.get::<ratio>() as f32
}

impl<'view, Message: 'view> From<Gauge> for Element<'view, Message> {
    fn from(gauge: Gauge) -> Self {
        FillGauge::new(
            bar_reach(gauge.fill),
            gauge.look.glyph_color(),
            gauge.height,
            gauge.line_widths.gauges_sliders_and_markers,
            gauge.line_widths.outlines_and_dividers,
        )
        .live(bar_reach(gauge.live))
        .into()
    }
}
