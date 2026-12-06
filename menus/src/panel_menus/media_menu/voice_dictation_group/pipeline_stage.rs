use std::time::Duration;

use notulist_client::{DictationPhase, GateVerdict, PipelineActivity, PipelineStage};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    SnapshotSource, voice_dictation_input::notulist_dbus_pipeline_activity::NotulistPipeline,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{VoiceDictationGroup, VoiceDictationSource};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::NodeIcon,
        panel_node::{Absence, Held, Indicator, PanelNode, Presence, Refresh},
    },
    panel_menus::media_menu::voice_dictation_group::{
        VoiceDictationInteraction, VoiceDictationMessage,
    },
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

pub struct PipelineStageNow<'model> {
    pub voice: &'model VoiceDictationGroup,
}

impl<'model> PanelNode<'model> for PipelineStageNow<'model> {
    type Message = VoiceDictationMessage;
    type Interaction = VoiceDictationInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(NotulistPipeline::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(match self.voice.pipeline.get() {
            Some(pipeline) => stage_icon(pipeline.activity.stage).into(),
            None => NOTULIST_PIPELINE_FALLBACK_GLYPH,
        })
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.voice
            .pipeline
            .sections_described_by(notulist_pipeline_hover_card)
    }
}

impl<'model> Indicator<'model> for PipelineStageNow<'model> {
    type Reading = NotulistPipeline;

    fn reading(&self) -> Held<'model, NotulistPipeline> {
        let pipeline_active = self.voice.dictation.get().is_some_and(|held_dictation| {
            matches!(
                held_dictation.phase,
                DictationPhase::Listening | DictationPhase::Finishing
            )
        });
        if !pipeline_active && self.voice.pipeline.failure().is_none() {
            return Held::Absent(Absence {
                status_look: StatusLook::default(),
                presence: Presence::Unlisted,
            });
        }
        Held::from(&self.voice.pipeline)
    }

    fn alert(
        &self,
        pipeline: &'model NotulistPipeline,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(
            NotulistPipeline::NAME,
            match pipeline.activity.stage {
                PipelineStage::Idle => StatusLook::default(),
                PipelineStage::Capturing => StatusLook {
                    severity: Severity::Good,
                    ..StatusLook::default()
                },
                PipelineStage::Gating
                | PipelineStage::DetectingLanguage
                | PipelineStage::Decoding
                | PipelineStage::Filtering
                | PipelineStage::Reconciling
                | PipelineStage::CleaningText => StatusLook {
                    activity: Activity::Pending,
                    ..StatusLook::default()
                },
            },
        )
    }

    fn refresh(
        &self,
        _config: &Config,
    ) -> Refresh<VoiceDictationMessage, VoiceDictationInteraction> {
        Refresh::Interaction(VoiceDictationGroup::refreshed_from(
            VoiceDictationSource::Pipeline,
        ))
    }
}
