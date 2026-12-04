use std::time::Duration;

const GLYPH_WIDTH_PER_TEXT_SIZE: f32 = 0.6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimelineScale {
    Linear,
    Logarithmic { knee: Duration },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimelineAxis {
    pub span_end: Duration,
    pub scale: TimelineScale,
}

impl TimelineAxis {
    #[must_use]
    pub fn axis_fraction(self, offset: Duration) -> f32 {
        let clamped_offset = offset.min(self.span_end).as_secs_f64();
        let span_seconds = self.span_end.as_secs_f64();
        if span_seconds <= 0.0 {
            return 0.0;
        }
        let fraction = match self.scale {
            TimelineScale::Linear => clamped_offset / span_seconds,
            TimelineScale::Logarithmic { knee } => {
                let knee_seconds = knee.as_secs_f64().max(f64::EPSILON);
                (clamped_offset / knee_seconds).ln_1p() / (span_seconds / knee_seconds).ln_1p()
            }
        };
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a fraction in 0..=1 fits an f32 for pixel placement"
        )]
        let pixel_fraction = fraction.clamp(0.0, 1.0) as f32;
        pixel_fraction
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpanInk {
    Faint,
    Strong,
    Accent,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpanWeight {
    Thin,
    Thick,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineSpan {
    pub from: Duration,
    pub until: Duration,
    pub ink: SpanInk,
    pub weight: SpanWeight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkShape {
    PointEvent,
    Interval { until: Duration },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkMeasure {
    Measured(String),
    Unmeasured,
}

impl MarkMeasure {
    #[must_use]
    pub fn measure_text(&self) -> &str {
        match self {
            MarkMeasure::Measured(measure_text) => measure_text,
            MarkMeasure::Unmeasured => "",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineMark {
    pub at: Duration,
    pub shape: MarkShape,
    pub glyph_svgs: Vec<&'static [u8]>,
    pub time_text: String,
    pub detail_text: String,
    pub measure: MarkMeasure,
    pub ink: SpanInk,
    pub rail_presence: RailPresence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RailPresence {
    OnCompactRail,
    LabeledColumnOnly,
}

impl TimelineMark {
    #[must_use]
    pub fn label_anchor(&self) -> Duration {
        match self.shape {
            MarkShape::PointEvent => self.at,
            MarkShape::Interval { until } => {
                self.at
                    + until
                        .checked_sub(self.at)
                        .expect("an interval ends after it starts")
                        / 2
            }
        }
    }
}

pub(super) fn marks_in_time_order(marks: Vec<TimelineMark>) -> Vec<TimelineMark> {
    let mut ordered_marks = marks;
    ordered_marks.sort_by_key(TimelineMark::label_anchor);
    ordered_marks
}

pub(super) fn glyphs_merged_by_time(marks: &[TimelineMark]) -> Vec<TimelineMark> {
    marks
        .iter()
        .filter(|mark| mark.rail_presence == RailPresence::OnCompactRail)
        .cloned()
        .fold(Vec::new(), |mut merged: Vec<TimelineMark>, mark| {
            match merged.last_mut() {
                Some(previous) if previous.at == mark.at => {
                    previous.glyph_svgs.extend(mark.glyph_svgs);
                }
                Some(_) | None => merged.push(mark),
            }
            merged
        })
}

pub(super) fn estimated_text_width(label_text: &str, text_size_px: f32) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "label lengths are a few dozen characters"
    )]
    let character_count = label_text.chars().count() as f32;
    character_count * text_size_px * GLYPH_WIDTH_PER_TEXT_SIZE
}

pub(super) fn center_inside(center: f32, extent: f32, available_extent: f32) -> f32 {
    let half_extent = extent / 2.0;
    if available_extent <= extent {
        return available_extent / 2.0;
    }
    center.clamp(half_extent, available_extent - half_extent)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PixelRun {
    pub start: f32,
    pub end: f32,
}

pub(super) fn runs_around_gaps(whole_run: PixelRun, gaps: &[PixelRun]) -> Vec<PixelRun> {
    let mut ordered_gaps = gaps.to_vec();
    ordered_gaps.sort_by(|earlier, later| earlier.start.total_cmp(&later.start));
    let mut visible_runs = Vec::new();
    let mut run_start = whole_run.start;
    for gap in ordered_gaps {
        if gap.end <= run_start || gap.start >= whole_run.end {
            continue;
        }
        if gap.start > run_start {
            visible_runs.push(PixelRun {
                start: run_start,
                end: gap.start,
            });
        }
        run_start = run_start.max(gap.end);
    }
    if run_start < whole_run.end {
        visible_runs.push(PixelRun {
            start: run_start,
            end: whole_run.end,
        });
    }
    visible_runs
}
