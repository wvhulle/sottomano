use std::collections::BTreeMap;

use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    GroupNode, KeyedGroupMessage, group_state_changed,
};
use sottomano_surfaces::{
    glyph_icons::icon_glyph::IconGlyph, menu_handles::menu_group_keys::MediaGroupKey,
};

use crate::media_menu::{MediaInput, MediaMenu, menu_routing::MediaMenuMessage};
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

use corredo::theming::text_color;
use notulist_dictation_proxy::Dictation6Proxy;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        BusLink, CardOffer, ChildEvent, DrawPlacement, GroupHeadline, GroupState, IndicatorNode,
        KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage, panel_node::PanelNode,
    },
    unit_switch::UnitSwitchMessage,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{SourceDelivery, logged_failure_task},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_key::IndicatorGroupFamily,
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
    pub indicators:
        BTreeMap<VoiceDictationIndicatorKey, Box<dyn IndicatorNode<VoiceDictationGroup>>>,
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for VoiceDictationGroup {
    type ChildKey = VoiceDictationIndicatorKey;
    type Child = dyn IndicatorNode<VoiceDictationGroup>;
    type ChildMessage = VoiceIndicatorMessage;
    type ChildInput<'parent> = &'parent VoiceDictationReadings;
    type Message = VoiceDictationMessage;

    fn child_keys(&self) -> impl Iterator<Item = VoiceDictationIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for VoiceDictationGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::VoiceDictation.title())
    }
}

impl Default for VoiceDictationGroup {
    fn default() -> Self {
        let state = GroupState::default();
        Self {
            readings: VoiceDictationReadings::default(),
            indicators: {
                let indicators: [(
                    VoiceDictationIndicatorKey,
                    Box<dyn IndicatorNode<VoiceDictationGroup>>,
                ); 8] = [
                    (
                        VoiceDictationIndicatorKey::DictationPhase,
                        Box::new(DictationPhaseSwitch::default()),
                    ),
                    (
                        VoiceDictationIndicatorKey::InterfaceMismatch,
                        Box::new(InterfaceMismatch::default()),
                    ),
                    (
                        VoiceDictationIndicatorKey::PipelineStage,
                        Box::new(PipelineStageNow::default()),
                    ),
                    (
                        VoiceDictationIndicatorKey::SpeechRuntime,
                        Box::new(SpeechRuntime::default()),
                    ),
                    (
                        VoiceDictationIndicatorKey::SpeechModel,
                        Box::new(SpeechModel::default()),
                    ),
                    (
                        VoiceDictationIndicatorKey::RuntimeConfiguration,
                        Box::new(RuntimeConfiguration::default()),
                    ),
                    (
                        VoiceDictationIndicatorKey::InferenceHardware,
                        Box::new(InferenceHardware::default()),
                    ),
                    (
                        VoiceDictationIndicatorKey::OutputProblems,
                        Box::new(OutputProblems::default()),
                    ),
                ];
                BTreeMap::from(indicators)
            },
            state,
        }
    }
}

impl VoiceDictationGroup {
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
}

impl GroupNode for VoiceDictationGroup {
    type Parent = MediaMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, _input: MediaInput<'node>) -> &'node VoiceDictationReadings {
        &self.readings
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::ChatTeardropText(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        _input: MediaInput<'node>,
        config: &'node Config,
        clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
            value: self[VoiceDictationIndicatorKey::DictationPhase].headline_value(
                VoiceDictationIndicatorKey::DictationPhase,
                &self.readings,
                config,
                clock,
            ),
            gestures: NodeGestures::default(),
        }
    }

    fn headline_card<'node>(
        &'node self,
        input: MediaInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        self[VoiceDictationIndicatorKey::DictationPhase].hover_card(
            self.child_input(input),
            config,
            clock,
        )
    }

    fn update(
        &mut self,
        group_key: &MediaGroupKey,
        message: VoiceDictationMessage,
        _input: MediaInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<VoiceDictationMessage> {
        match message {
            VoiceDictationMessage::Dictation(delivery) => {
                self.readings.dictation.receive(delivery, clock);
                Self::readings_changed(
                    &mut self.indicators,
                    |changed_key| *changed_key == VoiceDictationIndicatorKey::DictationPhase,
                    &self.readings,
                    group_key,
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
                Self::readings_changed(
                    &mut self.indicators,
                    |changed_key| *changed_key == VoiceDictationIndicatorKey::SpeechModel,
                    &self.readings,
                    group_key,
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
                event => Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    &self.readings,
                    group_key,
                    &self.state,
                    config,
                    clock,
                ),
            },
            VoiceDictationMessage::State(message) => {
                self.readings.session_bus.adopt(&message);
                self.readings.speech_runtime.adopt_buses(&message);
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: MediaInput<'_>,
        config: &Config,
    ) -> Subscription<VoiceDictationMessage> {
        self.dictation_feeds(config)
    }
}

impl From<KeyedGroupMessage<MediaGroupKey, VoiceDictationMessage>> for MediaMenuMessage {
    fn from(keyed: KeyedGroupMessage<MediaGroupKey, VoiceDictationMessage>) -> Self {
        MediaMenuMessage::VoiceDictation(keyed.message)
    }
}

impl TryFrom<MediaMenuMessage> for VoiceDictationMessage {
    type Error = MediaMenuMessage;

    fn try_from(message: MediaMenuMessage) -> Result<Self, MediaMenuMessage> {
        match message {
            MediaMenuMessage::VoiceDictation(message) => Ok(message),
            other => Err(other),
        }
    }
}
