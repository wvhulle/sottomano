use std::sync::Arc;

use sottomano_panel_nodes::group_indicators::node_tree::{BusLink, CardedNode, NodeValue};
use sottomano_surfaces::hover_cards::hover_card_body::{
    Caption, SectionBody, SectionContent, shown_hover_card::HoverCard,
};
use sottomano_system_readings::{
    system_protocol_clients::dbus_desktop_buses::SessionBus,
    voice_dictation_input::{
        huggingface_model_card::HuggingFaceModelCardSource,
        notulist_dbus_dictation::NotulistDictationSource,
        notulist_dbus_engine::NotulistEngineSource,
        notulist_dbus_interface_mismatch::NotulistInterfaceMismatchSource,
        notulist_dbus_output_problems::NotulistOutputProblemsSource,
        notulist_dbus_pipeline_activity::NotulistPipelineSource,
    },
};
mod dictation_phase;
mod inference_hardware;
mod interface_mismatch;
pub mod output_problems;
pub mod pipeline_stage;
mod runtime_configuration;
pub mod runtime_switch;
mod speech_model;
mod voice_dictation_node;

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::Element;
use notulist_dictation_proxy::{DictationEngine, EngineState, ModelOrigin};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        AlertDeclaration, DrawPlacement, GroupState, IndicatorState, NodeStateMessage, PanelNode,
        Presence,
    },
    toggle_control::SwitchPresses,
    unit_switch::{UnitSwitch, UnitSwitchFace},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
};
use sottomano_system_readings::{
    Source,
    systemd_units_journal::{ScopedSystemdUnit, SystemdUnitScope},
    voice_dictation_input::{
        huggingface_model_card::HuggingFaceModelCard, notulist_dbus_dictation::NotulistDictation,
        notulist_dbus_engine::NotulistEngine,
    },
};
use sottomano_toml_config::Config;

use self::{
    dictation_phase::{DictationPhaseMessage, DictationPhaseSwitch},
    inference_hardware::InferenceHardware,
    interface_mismatch::{InterfaceMismatch, InterfaceMismatchMessage},
    output_problems::{OutputProblems, OutputProblemsMessage},
    pipeline_stage::{PipelineStageMessage, PipelineStageNow},
    runtime_configuration::RuntimeConfiguration,
    runtime_switch::{SPEECH_RUNTIME_NAME, SpeechRuntime, SpeechRuntimeMessage},
    speech_model::SpeechModel,
};

pub(super) const DICTATION_GLYPH: Phosphor = Phosphor::UserSound(Weight::Regular);
const DICTATION_UNIT: &str = "notulist.service";
const RUNTIME_CONFIGURATION_NAME: &str = "Runtime configuration";
const INFERENCE_HARDWARE_NAME: &str = "Inference hardware";

#[derive(Clone, Copy)]
pub struct VoiceRowFromParent<'parent> {
    pub dictation: &'parent LatestSourceValue<NotulistDictationSource>,
    pub engine: &'parent LatestSourceValue<NotulistEngineSource>,
    pub model_card: &'parent LatestSourceValue<HuggingFaceModelCardSource>,
}

impl VoiceRowFromParent<'_> {
    pub(super) fn loaded_engine_section(
        engine: &NotulistEngine,
        describe: impl FnOnce(&DictationEngine) -> SectionBody,
    ) -> SectionBody {
        match &engine.engine {
            EngineState::SpeechModelReady(loaded) => describe(loaded),
            EngineState::LoadingSpeechModel => SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph("the speech model is loading".into()),
            },
            EngineState::SpeechModelUnavailable(_) => SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph("the speech model is unavailable".into()),
            },
        }
    }

    pub(super) fn loaded_engine(&self) -> Option<&DictationEngine> {
        match &self.engine.get()?.engine {
            EngineState::SpeechModelReady(engine) => Some(engine),
            EngineState::LoadingSpeechModel | EngineState::SpeechModelUnavailable(_) => None,
        }
    }

    pub(super) fn model_repository(&self) -> Option<String> {
        match ModelOrigin::from(self.loaded_engine()?) {
            ModelOrigin::HuggingFaceRepository(repository) => Some(repository),
            ModelOrigin::LocalFile => None,
        }
    }
}

pub struct VoiceDictationGroup {
    pub dictation: LatestSourceValue<NotulistDictationSource>,
    pub engine: LatestSourceValue<NotulistEngineSource>,
    pub model_card: LatestSourceValue<HuggingFaceModelCardSource>,
    pub dictation_phase: DictationPhaseSwitch,
    pub interface_mismatch: InterfaceMismatch,
    pub pipeline_stage: PipelineStageNow,
    pub speech_runtime: SpeechRuntime,
    pub speech_model: SpeechModel,
    pub runtime_configuration: RuntimeConfiguration,
    pub inference_hardware: InferenceHardware,
    pub output_problems: OutputProblems,
    pub state: GroupState,
    pub session_bus: BusLink<SessionBus>,
}

#[derive(Debug, Clone)]
pub enum VoiceDictationMessage {
    Dictation(Result<Arc<NotulistDictation>, <NotulistDictationSource as Source>::SourceError>),
    Engine(Result<Arc<NotulistEngine>, <NotulistEngineSource as Source>::SourceError>),
    ModelCard(
        Result<Arc<HuggingFaceModelCard>, <HuggingFaceModelCardSource as Source>::SourceError>,
    ),
    DictationPhase(DictationPhaseMessage),
    InterfaceMismatch(InterfaceMismatchMessage),
    PipelineStage(PipelineStageMessage),
    SpeechRuntime(SpeechRuntimeMessage),
    SpeechModel(NodeStateMessage),
    RuntimeConfiguration(NodeStateMessage),
    InferenceHardware(NodeStateMessage),
    OutputProblems(OutputProblemsMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for VoiceDictationMessage {
    fn from(message: NodeStateMessage) -> Self {
        VoiceDictationMessage::State(message)
    }
}

impl Default for VoiceDictationGroup {
    fn default() -> Self {
        let state = GroupState {
            alerting: AlertDeclaration::Declared,
            ..GroupState::from(IndicatorGroupIdentity::sole(
                IndicatorGroupFamily::VoiceDictation,
            ))
        };
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        let alerting_state = |name| IndicatorState {
            alerting: AlertDeclaration::Declared,
            ..row_state(name)
        };
        Self {
            session_bus: BusLink::Connecting,
            dictation: LatestSourceValue::default(),
            engine: LatestSourceValue::default(),
            model_card: LatestSourceValue::default(),
            dictation_phase: DictationPhaseSwitch {
                session_bus: BusLink::Connecting,
                state: alerting_state(NotulistDictationSource::NAME),
            },
            interface_mismatch: InterfaceMismatch {
                session_bus: BusLink::Connecting,
                mismatch: LatestSourceValue::default(),
                state: alerting_state(NotulistInterfaceMismatchSource::NAME),
            },
            pipeline_stage: PipelineStageNow {
                session_bus: BusLink::Connecting,
                pipeline: LatestSourceValue::default(),
                state: row_state(NotulistPipelineSource::NAME),
            },
            speech_runtime: SpeechRuntime {
                runtime: UnitSwitch::new(
                    ScopedSystemdUnit {
                        scope: SystemdUnitScope::UserSession,
                        unit_name: DICTATION_UNIT.to_owned(),
                    },
                    UnitSwitchFace {
                        name: SPEECH_RUNTIME_NAME.into(),
                        icon: Phosphor::Engine(Weight::Regular),
                        presses: SwitchPresses {
                            turning_on: "load the speech model and the input method so dictation \
                                         can start",
                            turning_off: "stop dictation, unload the speech model and free the GPU",
                        },
                    },
                    BusLink::Connecting,
                ),
                state: row_state(SPEECH_RUNTIME_NAME),
            },
            speech_model: SpeechModel {
                state: alerting_state(NotulistEngineSource::NAME),
            },
            runtime_configuration: RuntimeConfiguration {
                state: row_state(RUNTIME_CONFIGURATION_NAME),
            },
            inference_hardware: InferenceHardware {
                state: row_state(INFERENCE_HARDWARE_NAME),
            },
            output_problems: OutputProblems {
                session_bus: BusLink::Connecting,
                problems: LatestSourceValue::default(),
                state: alerting_state(NotulistOutputProblemsSource::NAME),
            },
            state,
        }
    }
}

impl VoiceDictationGroup {
    pub(super) fn row_input(&self) -> VoiceRowFromParent<'_> {
        VoiceRowFromParent {
            dictation: &self.dictation,
            engine: &self.engine,
            model_card: &self.model_card,
        }
    }

    pub(super) fn icon_view<'node>(config: &Config) -> Element<'node, VoiceDictationMessage> {
        IconGlyph::from(Phosphor::ChatTeardropText(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    pub(super) fn headline_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
    ) -> Element<'node, VoiceDictationMessage> {
        self.dictation_phase
            .view(config, clock, place, self.row_input(), &self.state)
            .map(VoiceDictationMessage::DictationPhase)
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, VoiceDictationMessage>> {
        let place = DrawPlacement::MenuRow(layout);
        let listed = |presence: Presence| presence == Presence::Listed;
        [
            Some(
                self.dictation_phase.state.menu_item(
                    self.dictation_phase
                        .view(config, clock, place, self.row_input(), &self.state)
                        .map(VoiceDictationMessage::DictationPhase),
                    &self.state,
                ),
            ),
            listed(self.interface_mismatch.presence()).then(|| {
                self.interface_mismatch.state.menu_item(
                    self.interface_mismatch
                        .view(config, clock, place, (), &self.state)
                        .map(VoiceDictationMessage::InterfaceMismatch),
                    &self.state,
                )
            }),
            listed(self.pipeline_stage.presence(self.row_input().dictation)).then(|| {
                self.pipeline_stage.state.menu_item(
                    self.pipeline_stage
                        .view(config, clock, place, (), &self.state)
                        .map(VoiceDictationMessage::PipelineStage),
                    &self.state,
                )
            }),
            listed(self.speech_runtime.presence()).then(|| {
                self.speech_runtime.state.menu_item(
                    self.speech_runtime
                        .view(config, clock, place, self.row_input(), &self.state)
                        .map(VoiceDictationMessage::SpeechRuntime),
                    &self.state,
                )
            }),
            listed(self.presence_of_speech_model()).then(|| {
                self.speech_model.state.menu_item(
                    self.speech_model
                        .view(config, clock, place, self.row_input(), &self.state)
                        .map(VoiceDictationMessage::SpeechModel),
                    &self.state,
                )
            }),
            listed(self.presence_of_runtime_configuration()).then(|| {
                self.runtime_configuration.state.menu_item(
                    self.runtime_configuration
                        .view(config, clock, place, self.row_input(), &self.state)
                        .map(VoiceDictationMessage::RuntimeConfiguration),
                    &self.state,
                )
            }),
            listed(self.presence_of_inference_hardware()).then(|| {
                self.inference_hardware.state.menu_item(
                    self.inference_hardware
                        .view(config, clock, place, self.row_input(), &self.state)
                        .map(VoiceDictationMessage::InferenceHardware),
                    &self.state,
                )
            }),
            listed(self.output_problems.presence()).then(|| {
                self.output_problems.state.menu_item(
                    self.output_problems
                        .view(config, clock, place, (), &self.state)
                        .map(VoiceDictationMessage::OutputProblems),
                    &self.state,
                )
            }),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    #[must_use]
    pub fn presence_of_speech_model(&self) -> Presence {
        let row_input = self.row_input();
        match NodeValue::from(row_input.engine) {
            NodeValue::Fresh(speech) | NodeValue::Stale(speech) => match speech.engine {
                EngineState::LoadingSpeechModel => Presence::Unlisted,
                EngineState::SpeechModelReady(_) | EngineState::SpeechModelUnavailable(_) => {
                    Presence::Listed
                }
            },
            NodeValue::Missing(cause) => cause.presence(),
            NodeValue::Valueless => Presence::Listed,
        }
    }

    #[must_use]
    pub fn presence_of_runtime_configuration(&self) -> Presence {
        let row_input = self.row_input();
        match row_input.loaded_engine() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    #[must_use]
    pub fn presence_of_inference_hardware(&self) -> Presence {
        let row_input = self.row_input();
        match row_input.loaded_engine() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }
}

impl VoiceDictationGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::VoiceDictation.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        let headline_name = self.dictation_phase.name();
        let row = self.state.headline_row(row, &headline_name);
        match row {
            name if *name == self.dictation_phase.name() => {
                Some(
                    self.dictation_phase
                        .hover_card(config, clock, self.row_input(), &self.state),
                )
            }
            name if *name == self.interface_mismatch.name() => Some(
                self.interface_mismatch
                    .hover_card(config, clock, (), &self.state),
            ),
            name if *name == self.pipeline_stage.name() => {
                Some(
                    self.pipeline_stage
                        .hover_card(config, clock, (), &self.state),
                )
            }
            name if *name == self.speech_runtime.name() => {
                Some(
                    self.speech_runtime
                        .hover_card(config, clock, self.row_input(), &self.state),
                )
            }
            name if *name == self.speech_model.name() => {
                Some(
                    self.speech_model
                        .hover_card(config, clock, self.row_input(), &self.state),
                )
            }
            name if *name == self.runtime_configuration.name() => Some(
                self.runtime_configuration
                    .hover_card(config, clock, self.row_input(), &self.state),
            ),
            name if *name == self.inference_hardware.name() => Some(
                self.inference_hardware
                    .hover_card(config, clock, self.row_input(), &self.state),
            ),
            name if *name == self.output_problems.name() => {
                Some(
                    self.output_problems
                        .hover_card(config, clock, (), &self.state),
                )
            }
            _ => Some(self.gestures(config, ()).hover_card(Vec::new())),
        }
    }
}
