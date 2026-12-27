use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::hover_card_body::SectionBody,
};
use sottomano_system_readings::ShellSource;
use sottomano_toml_config::{
    Config,
    percentage::Percentage,
    severity::{Crossing, SeverityLimits},
};
pub mod slider_control_indicator;
mod slider_control_updates;
mod slider_control_views;
pub mod slider_look;

use std::{borrow::Cow, ops::RangeInclusive};

use chrono::Locale;
use corredo::value_controls::{ExpandingSlider, ScrollWrites, SecondaryPress};
use iced::mouse::ScrollDelta;
use sottomano_surfaces::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, SliderReadout, ValueCell},
    },
    notification_toasts::announced_change::LevelChangeCounter,
};
use uom::si::{f64::Ratio, ratio};

use crate::group_indicators::indicator_drawing::{IndicatorFace, IndicatorReadout};

#[derive(Debug, Clone, PartialEq)]
pub struct SliderShownIndicator {
    pub face: IndicatorFace,
    pub readout: IndicatorReadout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SliderActivity {
    Active,
    Inactive,
}

impl From<SliderActivity> for Weight {
    fn from(activity: SliderActivity) -> Self {
        match activity {
            SliderActivity::Active => Weight::Fill,
            SliderActivity::Inactive => Weight::Regular,
        }
    }
}

pub struct SliderControl {
    pub name: Cow<'static, str>,
    pub expanding_slider: ExpandingSlider,
    slider_activity: SliderActivity,
    live: f32,
    pub readout: fn(f32, Locale) -> String,
    gauge: SliderGauge,
    label_format: SliderLabelFormat,
    icon: IconGlyph,
    glyph_source: SliderGlyphSource,
    severity_scale: SliderSeverityScale,
    level_announcing: SliderLevelAnnouncing,
    pub caption: SliderCaption,
}

pub const SLIDER_READOUT_TITLE: &str = "Value";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SliderGauge {
    Gauged,
    Ungauged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SliderCaption {
    Uncaptioned,
    Captioned(Cow<'static, str>),
}

#[derive(Clone, Copy)]
enum SliderLabelFormat {
    Unlabeled,
    Labeled(fn(f32, Locale) -> Option<String>),
}

#[derive(Clone, Copy)]
enum SliderGlyphSource {
    FixedIcon,
    ValueDriven(fn(f32, SliderActivity) -> Phosphor),
}

enum SliderSeverityScale {
    Unrated,
    Limited {
        crossing: Crossing,
        configured_limits: fn(&Config) -> SeverityLimits<Percentage>,
    },
}

enum SliderLevelAnnouncing {
    Silent,
    Announcing(LevelChangeCounter),
}

#[derive(Debug, Clone)]
pub enum ControlMessage {
    Press,
    Scroll(ScrollDelta),
    Set(f32),
    Release,
    DeviceAccepted {
        value: f32,
        write_outcome: Result<(), ControlWriteFailure>,
    },
    Persisted {
        value: f32,
        write_outcome: Result<(), ControlWriteFailure>,
    },
    Adjusted(f32),
    AdjustFailed,
    Sample(f32),
    Level(f32),
    Activity(SliderActivity),
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlWriteFailure {
    Rejected,
}

pub enum Action {
    None,
    Opened,
    Commit(f32),
    Adjust(f32),
    Right,
}

impl ShellSource for SliderControl {}

fn slider_value_body(slider: &SliderControl, _config: &Config, _clock: Clock) -> SectionBody {
    SectionBody::from(dictionary_table([LabeledValue::new(
        slider.name.clone().into_owned(),
        slider.readout_cell(),
    )]))
}

impl SliderControl {
    pub fn new(
        name: impl Into<Cow<'static, str>>,
        range: RangeInclusive<f32>,
        icon: impl Into<IconGlyph>,
    ) -> Self {
        Self {
            name: name.into(),
            expanding_slider: ExpandingSlider::new(range),
            slider_activity: SliderActivity::Active,
            live: 1.0,
            readout: |value, _| format!("{value:.0}"),
            gauge: SliderGauge::Gauged,
            label_format: SliderLabelFormat::Unlabeled,
            icon: icon.into(),
            glyph_source: SliderGlyphSource::FixedIcon,
            severity_scale: SliderSeverityScale::Unrated,
            level_announcing: SliderLevelAnnouncing::Silent,
            caption: SliderCaption::Uncaptioned,
        }
    }

    #[must_use]
    pub fn readout(mut self, format: fn(f32, Locale) -> String) -> Self {
        self.readout = format;
        self
    }

    #[must_use]
    pub fn scroll_step(self, step: f32) -> Self {
        Self {
            expanding_slider: self.expanding_slider.scroll_step(step),
            ..self
        }
    }

    #[must_use]
    pub fn slider_step(self, step: f32) -> Self {
        Self {
            expanding_slider: self.expanding_slider.slider_step(step),
            ..self
        }
    }

    #[must_use]
    pub fn label(mut self, format: fn(f32, Locale) -> Option<String>) -> Self {
        self.label_format = SliderLabelFormat::Labeled(format);
        self.gauge = SliderGauge::Ungauged;
        self
    }

    #[must_use]
    pub fn label_with_gauge(mut self, format: fn(f32, Locale) -> Option<String>) -> Self {
        self.label_format = SliderLabelFormat::Labeled(format);
        self
    }

    #[must_use]
    pub fn icon_only(mut self) -> Self {
        self.gauge = SliderGauge::Ungauged;
        self
    }

    #[must_use]
    pub fn glyph(mut self, glyph: fn(f32, SliderActivity) -> Phosphor) -> Self {
        self.glyph_source = SliderGlyphSource::ValueDriven(glyph);
        self
    }

    #[must_use]
    pub fn limited_by(
        mut self,
        crossing: Crossing,
        configured_limits: fn(&Config) -> SeverityLimits<Percentage>,
    ) -> Self {
        self.severity_scale = SliderSeverityScale::Limited {
            crossing,
            configured_limits,
        };
        self
    }

    #[must_use]
    pub fn right_click(self, does: &'static str) -> Self {
        Self {
            expanding_slider: self
                .expanding_slider
                .secondary_press(SecondaryPress::Reported { does }),
            ..self
        }
    }

    #[must_use]
    pub fn relative_scroll(self) -> Self {
        Self {
            expanding_slider: self.expanding_slider.scroll_writes(ScrollWrites::Relative),
            ..self
        }
    }

    #[must_use]
    pub fn announces_level(mut self, summary_text: &'static str) -> Self {
        self.level_announcing =
            SliderLevelAnnouncing::Announcing(LevelChangeCounter::new(summary_text));
        self
    }

    fn range_fill(&self) -> Ratio {
        Ratio::new::<ratio::ratio>(f64::from(self.expanding_slider.fraction_of_range()))
    }

    pub fn close(&mut self) {
        self.expanding_slider.close();
    }

    #[allow(clippy::cast_possible_truncation)]
    pub fn scroll_by(&mut self, scroll_step: Percentage) {
        self.expanding_slider.scroll_step = Ratio::from(scroll_step).get::<ratio::percent>() as f32;
    }

    pub fn set_icon(&mut self, icon: impl Into<IconGlyph>) {
        self.icon = icon.into();
    }

    #[must_use]
    pub fn readout_text(&self, locale: Locale) -> String {
        (self.readout)(self.expanding_slider.synced_value.shown_value(), locale)
    }

    #[must_use]
    pub fn readout_cell(&self) -> ValueCell {
        ValueCell::Readout(SliderReadout::new(
            self.expanding_slider.synced_value.shown_value(),
            self.readout,
        ))
    }

    #[must_use]
    pub fn readout_section(&self, config: &Config, clock: Clock) -> Section {
        Section::shell(SLIDER_READOUT_TITLE, self, config, clock, slider_value_body)
    }

    #[must_use]
    pub fn readout_hover_card(&self, config: &Config, clock: Clock) -> Vec<Section> {
        vec![self.readout_section(config, clock)]
    }
}

#[allow(clippy::cast_precision_loss)]
#[must_use]
pub fn percent_f(percent: i64) -> f32 {
    percent as f32
}

#[allow(clippy::cast_possible_truncation)]
#[must_use]
pub fn as_percent(value: f32) -> i64 {
    value.round() as i64
}
