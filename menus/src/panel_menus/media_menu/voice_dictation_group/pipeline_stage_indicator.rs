use std::time::Duration;

use notulist_client::{DictationPhase, GateVerdict, PipelineActivity, PipelineStage};
use sottomano_surfaces::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_readings::{
    SnapshotSource, voice_dictation_input::notulist_dbus_pipeline_activity::NotulistPipeline,
};
use sottomano_toml_config::severity::Severity;

use super::{VoiceDictationGroup, VoiceDictationSource};
use crate::group_indicators::{
    group_indicator::GroupIndicator, indicator_group_content::IndicatorListing,
};

fn stage_rows(activity: &PipelineActivity) -> impl Iterator<Item = LabeledValue> {
    let last_tick = activity.last_tick.as_ref();
    let decoded_tick = last_tick.filter(|report| report.decode.ran);
    [
        Some(LabeledValue::new("Stage", stage_text(activity.stage))),
        decoded_tick
            .map(|report| report.language.chosen_language.clone())
            .map(|chosen_language| LabeledValue::new("Language", chosen_language)),
        decoded_tick
            .and_then(|report| seconds_cell(report.whisper_secs()))
            .map(|decode_time| LabeledValue::new("Decode time", decode_time)),
        decoded_tick
            .and_then(|report| seconds_cell(report.decode.audio_secs))
            .map(|audio_length| LabeledValue::new("Audio length", audio_length)),
        last_tick
            .and_then(|report| gate_text(report.gate.verdict))
            .map(|gate_verdict| LabeledValue::new("Gate", gate_verdict)),
    ]
    .into_iter()
    .flatten()
}

pub(crate) const NOTULIST_PIPELINE_FALLBACK_GLYPH: IconGlyph =
    IconGlyph::Phosphor(Phosphor::Pulse(Weight::Regular));

pub fn notulist_pipeline_indicator(pipeline: &NotulistPipeline) -> GroupIndicator<'_> {
    let state = match pipeline.activity.stage {
        PipelineStage::Idle => IndicatorState {
            activity: Activity::On,
            severity: Severity::Normal,
        },
        PipelineStage::Capturing => IndicatorState {
            activity: Activity::On,
            severity: Severity::Good,
        },
        PipelineStage::Gating
        | PipelineStage::DetectingLanguage
        | PipelineStage::Decoding
        | PipelineStage::Filtering
        | PipelineStage::Reconciling
        | PipelineStage::CleaningText => IndicatorState {
            activity: Activity::Pending,
            severity: Severity::Normal,
        },
    };
    GroupIndicator::glyph_only(
        NotulistPipeline::NAME,
        stage_icon(pipeline.activity.stage).into(),
        state,
    )
    .with_hover_card(Box::new(move |_| notulist_pipeline_hover_card(pipeline)))
}

pub fn notulist_pipeline_hover_card(pipeline: &NotulistPipeline) -> Vec<Section> {
    vec![Section::new(
        "Activity",
        dictionary_table(stage_rows(&pipeline.activity)),
    )]
}

const fn stage_icon(stage: PipelineStage) -> Phosphor {
    match stage {
        PipelineStage::Idle => Phosphor::Pulse(Weight::Regular),
        PipelineStage::Capturing => Phosphor::Waveform(Weight::Regular),
        PipelineStage::Gating | PipelineStage::Filtering => Phosphor::Funnel(Weight::Regular),
        PipelineStage::DetectingLanguage => Phosphor::Translate(Weight::Regular),
        PipelineStage::Decoding => Phosphor::Sparkle(Weight::Regular),
        PipelineStage::Reconciling => Phosphor::ArrowsClockwise(Weight::Regular),
        PipelineStage::CleaningText => Phosphor::TextAa(Weight::Regular),
    }
}

const fn stage_text(stage: PipelineStage) -> &'static str {
    match stage {
        PipelineStage::Idle => "idle",
        PipelineStage::Capturing => "capturing audio",
        PipelineStage::Gating => "checking for speech",
        PipelineStage::DetectingLanguage => "detecting the language",
        PipelineStage::Decoding => "decoding speech",
        PipelineStage::Filtering => "discarding empty output",
        PipelineStage::Reconciling => "reconciling with typed text",
        PipelineStage::CleaningText => "cleaning up the text",
    }
}

const fn gate_text(verdict: GateVerdict) -> Option<&'static str> {
    match verdict {
        GateVerdict::Passed => None,
        GateVerdict::TooShort => Some("too short to decode"),
    }
}

fn seconds_cell(seconds: f64) -> Option<ValueCell> {
    Duration::try_from_secs_f64(seconds)
        .inspect_err(|conversion_failure| {
            tracing::debug!(
                "voice dictation: stage duration {seconds}s is not representable: \
                 {conversion_failure}"
            );
        })
        .ok()
        .map(ValueCell::duration)
}

impl VoiceDictationGroup {
    pub(super) fn pipeline_listing(&self) -> IndicatorListing<'_> {
        let pipeline_active = self.dictation.get().is_some_and(|held_dictation| {
            matches!(
                held_dictation.phase,
                DictationPhase::Listening | DictationPhase::Finishing
            )
        });
        if !pipeline_active && self.pipeline.failure().is_none() {
            return IndicatorListing::Listed(Vec::new());
        }
        self.pipeline
            .indicator_listing(
                |held_snapshot| notulist_pipeline_indicator(held_snapshot).when_shown(),
                NOTULIST_PIPELINE_FALLBACK_GLYPH,
            )
            .map_indicators(|row| self.pipeline_indicator(row))
    }

    fn pipeline_indicator<'view>(
        &'view self,
        pipeline_row: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        pipeline_row
            .with_hover_card(Box::new(move |_| {
                self.pipeline
                    .sections_described_by(notulist_pipeline_hover_card)
            }))
            .refreshed_by(Self::refreshed_from(VoiceDictationSource::Pipeline))
    }
}

#[cfg(test)]
mod tests {
    use notulist_client::InferenceTickReport;

    use super::*;

    fn indicator_keys(activity: &PipelineActivity) -> Vec<ValueCell> {
        stage_rows(activity).map(|row| row.key.clone()).collect()
    }

    fn cells(keys: &[&str]) -> Vec<ValueCell> {
        keys.iter().copied().map(ValueCell::from).collect()
    }

    #[test]
    fn without_a_finished_pass_only_the_stage_shows() {
        let activity = PipelineActivity {
            stage: PipelineStage::Capturing,
            last_tick: None,
        };
        assert_eq!(indicator_keys(&activity), cells(&["Stage"]));
    }

    #[test]
    fn a_decoded_pass_shows_language_timing_and_audio_as_separate_rows() {
        let mut report = InferenceTickReport::default();
        report.decode.ran = true;
        report.language.chosen_language = "nl".to_owned();
        report.language.elapsed_secs = 0.1;
        report.decode.elapsed_secs = 0.32;
        report.decode.audio_secs = 6.24;
        let activity = PipelineActivity {
            stage: PipelineStage::Decoding,
            last_tick: Some(report.clone()),
        };
        assert_eq!(
            indicator_keys(&activity),
            cells(&["Stage", "Language", "Decode time", "Audio length"])
        );
    }

    #[test]
    fn a_gated_pass_shows_only_the_gate_verdict() {
        let mut report = InferenceTickReport::default();
        report.gate.verdict = GateVerdict::TooShort;
        let activity = PipelineActivity {
            stage: PipelineStage::Gating,
            last_tick: Some(report),
        };
        assert_eq!(indicator_keys(&activity), cells(&["Stage", "Gate"]));
    }
}
