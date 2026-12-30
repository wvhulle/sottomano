use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
    time::Duration,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, Subscription, widget::Space};
use notulist_dictation_proxy::{DictationPhase, GateVerdict, PipelineActivity, PipelineStage};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, NodeValue, Presence, SectionNode,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_keys::voice_dictation_indicators::VoiceDictationIndicatorKey,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    Source,
    voice_dictation_input::notulist_dbus_pipeline_activity::{
        NotulistPipeline, NotulistPipelineSource,
    },
};
use sottomano_toml_config::Config;

use super::{VoiceDictationGroup, VoiceDictationReadings, VoiceIndicatorMessage};

fn stage_look(stage: PipelineStage) -> StatusLook {
    match stage {
        PipelineStage::Idle | PipelineStage::Capturing => StatusLook::default(),
        PipelineStage::Gating
        | PipelineStage::DetectingLanguage
        | PipelineStage::Decoding
        | PipelineStage::Filtering
        | PipelineStage::Reconciling
        | PipelineStage::CleaningText => StatusLook {
            activity: Activity::Pending,
            ..StatusLook::default()
        },
    }
}

fn stage_rows(activity: &PipelineActivity) -> impl Iterator<Item = LabeledValue> {
    let last_tick = activity.last_tick.as_ref();
    let decoded_tick = last_tick.filter(|report| report.decode.ran);
    [
        Some(LabeledValue::new("Stage", stage_text(activity.stage))),
        decoded_tick
            .map(|report| report.language.chosen_language.to_string())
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

fn notulist_pipeline_section(pipeline: &NotulistPipeline) -> SectionBody {
    SectionBody::from(dictionary_table(stage_rows(&pipeline.activity)))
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
            tracing::debug!(%seconds, error = %conversion_failure, "voice dictation: stage duration s is not representable");
        })
        .ok()
        .map(ValueCell::duration)
}

pub struct PipelineStageNow {
    pub state: ChildState,
    pub pipeline: LatestSourceValue<NotulistPipelineSource>,
    pub sections: BTreeMap<PipelineStageSection, SectionNode<PipelineStageNow>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PipelineStageSection {
    LastPass,
}

impl Default for PipelineStageNow {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            pipeline: LatestSourceValue::default(),
            sections: BTreeMap::from([(
                PipelineStageSection::LastPass,
                SectionNode::<PipelineStageNow>::listed(
                    NotulistPipelineSource::NAME,
                    |node, _input, _config, _clock| {
                        node.pipeline.section(notulist_pipeline_section)
                    },
                ),
            )]),
        }
    }
}

impl Display for PipelineStageNow {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        VoiceDictationIndicatorKey::PipelineStage.fmt(formatter)
    }
}

impl Index<PipelineStageSection> for PipelineStageNow {
    type Output = SectionNode<PipelineStageNow>;

    fn index(&self, section: PipelineStageSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for PipelineStageNow {
    type ChildKey = PipelineStageSection;
    type Child = SectionNode<PipelineStageNow>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent VoiceDictationReadings;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = PipelineStageSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<VoiceDictationGroup> for PipelineStageNow {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: &VoiceDictationReadings, _clock: Clock) -> Presence {
        let pipeline_active = input.dictation.get().is_some_and(|dictation| {
            matches!(
                dictation.phase,
                DictationPhase::Listening | DictationPhase::Finishing
            )
        });
        if pipeline_active || self.pipeline.failure().is_some() {
            Presence::Listed
        } else {
            Presence::Unlisted
        }
    }
    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Pulse(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _input: &'node VoiceDictationReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, VoiceIndicatorMessage> {
        let size = config.theme.font.icon_size_px;
        match self.pipeline.get() {
            Some(pipeline) => status_glyph(
                IconGlyph::from(stage_icon(pipeline.activity.stage)),
                stage_look(pipeline.activity.stage),
                size,
            ),
            None => self.node_glyph().view(size, text_color),
        }
    }
    fn value<'node>(
        &'node self,
        _input: &'node VoiceDictationReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, VoiceIndicatorMessage> {
        ControlledValue::Uncontrolled(
            NodeValue::from(&self.pipeline).view(config, |_| Space::new().into()),
        )
    }

    fn update(
        &mut self,
        message: VoiceIndicatorMessage,
        _input: &VoiceDictationReadings,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<VoiceIndicatorMessage>> {
        let VoiceIndicatorMessage::Pipeline(delivery) = message else {
            return NodeAction::None;
        };
        self.pipeline.receive(delivery, clock);
        NodeAction::None
    }

    fn subscription(
        &self,
        input: &VoiceDictationReadings,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<VoiceIndicatorMessage> {
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => input
                .session_bus
                .subscription(|session_bus| {
                    source_subscription(NotulistPipelineSource { session_bus })
                })
                .map(VoiceIndicatorMessage::Pipeline),
        }
    }
}
