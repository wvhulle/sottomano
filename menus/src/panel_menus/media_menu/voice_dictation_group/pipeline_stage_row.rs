use std::time::Duration;

use iced::{Element, Subscription};
use notulist_client::{DictationPhase, GateVerdict, PipelineActivity, PipelineStage};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::{LabeledValue, ValueCell},
    },
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    SnapshotSource, voice_dictation_input::notulist_dbus_pipeline_activity::NotulistPipeline,
};
use sottomano_toml_config::severity::Severity;

use super::{VoiceDictationGroup, VoiceDictationSource};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        media_menu::voice_dictation_group::VoiceDictationGroupNode, menu_routing::PanelMenusMessage,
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

pub fn notulist_pipeline_indicator(pipeline: &NotulistPipeline) -> GroupIndicator<'_> {
    let state = match pipeline.activity.stage {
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
    };
    GroupIndicator::glyph_only(
        NotulistPipeline::NAME,
        stage_icon(pipeline.activity.stage).into(),
    )
    .with_status_look(state)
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
    pub(super) fn pipeline_rows(&self) -> Vec<GroupIndicator<'_>> {
        let pipeline_active = self.dictation.get().is_some_and(|held_dictation| {
            matches!(
                held_dictation.phase,
                DictationPhase::Listening | DictationPhase::Finishing
            )
        });
        if !pipeline_active && self.pipeline.failure().is_none() {
            return Vec::new();
        }
        self.pipeline
            .indicator_rows(
                |held_snapshot| notulist_pipeline_indicator(held_snapshot).when_shown(),
                NOTULIST_PIPELINE_FALLBACK_GLYPH,
            )
            .into_iter()
            .map(|row| self.pipeline_indicator(row))
            .collect()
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

pub struct PipelineStageRow<'model> {
    pub group: VoiceDictationGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for PipelineStageRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
