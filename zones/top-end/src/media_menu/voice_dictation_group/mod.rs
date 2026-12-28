mod dictation_phase;
mod inference_hardware;
mod interface_mismatch;
mod output_problems;
mod pipeline_stage;
mod runtime_configuration;
mod runtime_switch;
mod speech_model;
mod voice_dictation_feeds;
mod voice_dictation_readings;

use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::Element;
use notulist_dictation_proxy::Dictation6Proxy;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        BusLink, CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState,
        IndicatorNode, KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage,
        panel_node::PanelNode,
    },
    unit_switch::UnitSwitchMessage,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{SourceDelivery, logged_failure_task},
        clock::Clock,
    },
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::voice_dictation_indicators::VoiceDictationIndicatorKey,
};
use sottomano_system_readings::{
    Source,
    voice_dictation_input::{
        huggingface_model_card::{HuggingFaceModelCard, HuggingFaceModelCardSource},
        notulist_dbus_dictation::{NotulistDictation, NotulistDictationSource},
        notulist_dbus_engine::NotulistEngineSource,
        notulist_dbus_interface_mismatch::{
            NotulistInterfaceMismatch, NotulistInterfaceMismatchSource,
        },
        notulist_dbus_output_problems::{NotulistOutputProblems, NotulistOutputProblemsSource},
        notulist_dbus_pipeline_activity::{NotulistPipeline, NotulistPipelineSource},
    },
};
use sottomano_toml_config::Config;

pub use self::voice_dictation_readings::VoiceDictationReadings;
use self::{
    dictation_phase::DictationPhaseSwitch, inference_hardware::InferenceHardware,
    interface_mismatch::InterfaceMismatch, output_problems::OutputProblems,
    pipeline_stage::PipelineStageNow, runtime_configuration::RuntimeConfiguration,
    runtime_switch::SpeechRuntime, speech_model::SpeechModel,
    voice_dictation_readings::loaded_engine_section,
};

pub struct VoiceDictationGroup {
    pub readings: VoiceDictationReadings,
    pub indicators: ChildNodes<VoiceDictationGroup>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum VoiceIndicatorMessage {
    ToggleRecording,
    SpeechRuntimePressed,
    InterfaceMismatch(
        Result<NotulistInterfaceMismatch, <NotulistInterfaceMismatchSource as Source>::SourceError>,
    ),
    Pipeline(Result<NotulistPipeline, <NotulistPipelineSource as Source>::SourceError>),
    OutputProblems(
        Result<NotulistOutputProblems, <NotulistOutputProblemsSource as Source>::SourceError>,
    ),
}

#[derive(Debug, Clone)]
pub enum VoiceDictationMessage {
    Dictation(Result<NotulistDictation, <NotulistDictationSource as Source>::SourceError>),
    Engine(Box<SourceDelivery<NotulistEngineSource>>),
    ModelCard(Result<HuggingFaceModelCard, <HuggingFaceModelCardSource as Source>::SourceError>),
    SpeechRuntime(UnitSwitchMessage),
    Indicator(KeyedChildEvent<VoiceDictationIndicatorKey, VoiceIndicatorMessage>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<VoiceDictationIndicatorKey, VoiceIndicatorMessage>>
    for VoiceDictationMessage
{
    fn from(event: KeyedChildEvent<VoiceDictationIndicatorKey, VoiceIndicatorMessage>) -> Self {
        VoiceDictationMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for VoiceDictationMessage {
    fn from(message: NodeStateMessage) -> Self {
        VoiceDictationMessage::State(message)
    }
}

impl Index<VoiceDictationIndicatorKey> for VoiceDictationGroup {
    type Output = dyn IndicatorNode<VoiceDictationGroup>;

    fn index(&self, key: VoiceDictationIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for VoiceDictationGroup {
    type ChildKey = VoiceDictationIndicatorKey;
    type Child = dyn IndicatorNode<VoiceDictationGroup>;
    type ChildMessage = VoiceIndicatorMessage;
    type ChildInput<'parent> = &'parent VoiceDictationReadings;
    type Message = VoiceDictationMessage;

    fn child_keys(&self) -> impl Iterator<Item = VoiceDictationIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for VoiceDictationGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::VoiceDictation.title())
    }
}

impl Default for VoiceDictationGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(
            IndicatorGroupFamily::VoiceDictation,
        ));
        Self {
            readings: VoiceDictationReadings::default(),
            indicators: ChildNodes::default()
                .quiet(
                    &state,
                    VoiceDictationIndicatorKey::DictationPhase,
                    DictationPhaseSwitch::default(),
                )
                .quiet(
                    &state,
                    VoiceDictationIndicatorKey::InterfaceMismatch,
                    InterfaceMismatch::default(),
                )
                .quiet(
                    &state,
                    VoiceDictationIndicatorKey::PipelineStage,
                    PipelineStageNow::default(),
                )
                .quiet(
                    &state,
                    VoiceDictationIndicatorKey::SpeechRuntime,
                    SpeechRuntime::default(),
                )
                .quiet(
                    &state,
                    VoiceDictationIndicatorKey::SpeechModel,
                    SpeechModel::default(),
                )
                .quiet(
                    &state,
                    VoiceDictationIndicatorKey::RuntimeConfiguration,
                    RuntimeConfiguration::default(),
                )
                .quiet(
                    &state,
                    VoiceDictationIndicatorKey::InferenceHardware,
                    InferenceHardware::default(),
                )
                .quiet(
                    &state,
                    VoiceDictationIndicatorKey::OutputProblems,
                    OutputProblems::default(),
                ),
            state,
        }
    }
}

impl VoiceDictationGroup {
    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, VoiceDictationMessage>> {
        self.indicators
            .menu_rows(&self.readings, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, VoiceDictationMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::ChatTeardropText(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: self.indicators.value(
                    VoiceDictationIndicatorKey::DictationPhase,
                    &self.readings,
                    config,
                    clock,
                ),
                gestures: NodeGestures::default(),
            },
            &self.readings,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        let headline = NodeName::fixed(NotulistDictationSource::NAME);
        self.indicators.named_card(
            self.state.headline_row(row, &headline),
            &self.readings,
            config,
            clock,
        )
    }

    fn toggled_recording(&self) -> NodeAction<VoiceDictationMessage> {
        let BusLink::Connected(session_bus) = &self.readings.session_bus else {
            return NodeAction::None;
        };
        let session_bus = session_bus.connection.clone();
        logged_failure_task("notulist toggle recording".to_owned(), async move {
            Dictation6Proxy::new(&session_bus).await?.toggle().await
        })
        .into()
    }

    pub fn update(
        &mut self,
        message: VoiceDictationMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<VoiceDictationMessage> {
        match message {
            VoiceDictationMessage::Dictation(delivery) => {
                self.readings.dictation.receive(delivery, clock);
                self.indicators.reading_changed(
                    VoiceDictationIndicatorKey::DictationPhase,
                    &self.readings,
                    &self.state,
                    config,
                    clock,
                )
            }
            VoiceDictationMessage::Engine(delivery) => {
                self.readings.engine.receive(*delivery, clock);
                match self.readings.model_repository() {
                    Some(_) => self.readings.model_card.inputs_found(),
                    None => self.readings.model_card.inputs_missing(),
                }
                self.indicators.reading_changed(
                    VoiceDictationIndicatorKey::SpeechModel,
                    &self.readings,
                    &self.state,
                    config,
                    clock,
                )
            }
            VoiceDictationMessage::ModelCard(delivery) => {
                self.readings.model_card.receive(delivery, clock);
                NodeAction::None
            }
            VoiceDictationMessage::SpeechRuntime(message) => self
                .readings
                .speech_runtime
                .update(message, clock)
                .map(VoiceDictationMessage::SpeechRuntime)
                .into(),
            VoiceDictationMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(VoiceIndicatorMessage::ToggleRecording) => {
                    self.toggled_recording()
                }
                ChildEvent::Node(VoiceIndicatorMessage::SpeechRuntimePressed) => self
                    .readings
                    .speech_runtime
                    .press()
                    .map(VoiceDictationMessage::SpeechRuntime)
                    .into(),
                event => {
                    self.indicators
                        .update(key, event, &self.readings, &self.state, config, clock)
                }
            },
            VoiceDictationMessage::State(message) => {
                self.readings.session_bus.adopt(&message);
                self.readings.speech_runtime.adopt_buses(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }
}
