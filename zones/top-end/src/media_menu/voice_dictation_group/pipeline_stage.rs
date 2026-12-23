use std::{sync::Arc, time::Duration};

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, Subscription, widget::Space};
use notulist_dictation_proxy::{DictationPhase, GateVerdict, PipelineActivity, PipelineStage};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
    NodeStateMessage, NodeValue, PanelItem, PanelNode, Presence,
};
use sottomano_surfaces::{
    background_runtime::{background_work::pushed_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    Source,
    system_protocol_clients::dbus_desktop_buses::SessionBus,
    voice_dictation_input::{
        notulist_dbus_dictation::NotulistDictationSource,
        notulist_dbus_pipeline_activity::{NotulistPipeline, NotulistPipelineSource},
    },
};
use sottomano_toml_config::{Config, severity::Severity};

const PIPELINE_IDLE_GLYPH: Phosphor = Phosphor::Pulse(Weight::Regular);

fn stage_look(stage: PipelineStage) -> StatusLook {
    match stage {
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

#[must_use]
pub fn notulist_pipeline_section(pipeline: &NotulistPipeline) -> SectionBody {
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
    pub pipeline: LatestSourceValue<NotulistPipelineSource>,
    pub state: IndicatorState,
    pub session_bus: BusLink<SessionBus>,
}

#[derive(Debug, Clone)]
pub enum PipelineStageMessage {
    Pipeline(Result<Arc<NotulistPipeline>, <NotulistPipelineSource as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for PipelineStageMessage {
    fn from(message: NodeStateMessage) -> Self {
        PipelineStageMessage::State(message)
    }
}

impl PipelineStageNow {
    #[must_use]
    pub fn presence(&self, dictation: &LatestSourceValue<NotulistDictationSource>) -> Presence {
        let pipeline_active = dictation.get().is_some_and(|dictation| {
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

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, PipelineStageMessage> {
        let size = config.theme.font.icon_size_px;
        match self.pipeline.get() {
            Some(pipeline) => status_glyph(
                IconGlyph::from(stage_icon(pipeline.activity.stage)),
                stage_look(pipeline.activity.stage),
                size,
            ),
            None => IconGlyph::from(PIPELINE_IDLE_GLYPH).view(size, text_color),
        }
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
    ) -> Element<'node, PipelineStageMessage> {
        NodeValue::from(&self.pipeline).view(config, |_| Space::new().into())
    }
}

impl PanelNode for PipelineStageNow {
    type Message = PipelineStageMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, PipelineStageMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(self.value_view(config))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config))
                .value(self.value_view(config))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config),
        }
    }

    fn update(
        &mut self,
        message: PipelineStageMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<PipelineStageMessage> {
        match message {
            PipelineStageMessage::Pipeline(delivery) => {
                self.pipeline.receive_pushed(delivery);
                NodeAction::None
            }
            PipelineStageMessage::State(message) => {
                self.session_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<PipelineStageMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .session_bus
                .subscription(|session_bus| {
                    pushed_subscription(NotulistPipelineSource { session_bus })
                })
                .map(PipelineStageMessage::Pipeline),
        }
    }
}

impl CardedNode for PipelineStageNow {
    fn name(&self) -> NodeName {
        NodeName::fixed(NotulistPipelineSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = { self.pipeline.section(notulist_pipeline_section) };
        self.gestures(config, from_parent).hover_card([sections])
    }
}
