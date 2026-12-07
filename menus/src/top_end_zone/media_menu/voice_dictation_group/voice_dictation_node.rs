use corredo::popovers::{MenuRow, MenuRowContent, MenuRowEmphasis};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::voice_dictation_input::{
    huggingface_model_card::HuggingFaceModelCard, notulist_dbus_dictation::NotulistDictation,
    notulist_dbus_engine::NotulistEngine,
};
use sottomano_toml_config::Config;

use super::{
    VoiceDictationGroup, VoiceDictationMessage,
    dictation_notices::dictation_notices,
    dictation_phase::{DictationPhaseMessage, DictationPhaseSwitch},
    interface_mismatch::InterfaceMismatchMessage,
    output_problems::OutputProblemsMessage,
    pipeline_stage::PipelineStageMessage,
    runtime_switch::SpeechRuntimeMessage,
    speech_model::SpeechModel,
};
use crate::group_indicators::node_tree::{
    Liveness, NodeAction, NodeFeed, NodePlace, NodeStateMessage, PanelItem, PanelNode, PinState,
    Presence,
};

impl VoiceDictationGroup {
    fn to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<VoiceDictationMessage> {
        NodeAction::Batch(vec![
            self.dictation_phase
                .update(DictationPhaseMessage::State(message.clone()), config, clock)
                .map(VoiceDictationMessage::DictationPhase),
            self.interface_mismatch
                .update(
                    InterfaceMismatchMessage::State(message.clone()),
                    config,
                    clock,
                )
                .map(VoiceDictationMessage::InterfaceMismatch),
            self.pipeline_stage
                .update(PipelineStageMessage::State(message.clone()), config, clock)
                .map(VoiceDictationMessage::PipelineStage),
            self.speech_runtime
                .update(SpeechRuntimeMessage::State(message.clone()), config, clock)
                .map(VoiceDictationMessage::SpeechRuntime),
            self.speech_model
                .update(message.clone(), config, clock)
                .map(VoiceDictationMessage::SpeechModel),
            self.runtime_configuration
                .update(message.clone(), config, clock)
                .map(VoiceDictationMessage::RuntimeConfiguration),
            self.inference_hardware
                .update(message.clone(), config, clock)
                .map(VoiceDictationMessage::InferenceHardware),
            self.output_problems
                .update(OutputProblemsMessage::State(message.clone()), config, clock)
                .map(VoiceDictationMessage::OutputProblems),
        ])
    }
}

impl PanelNode for VoiceDictationGroup {
    type Message = VoiceDictationMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, VoiceDictationMessage> {
        match place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(self.headline_view(config, clock, NodePlace::Handle(Default::default())))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => {
                let readings = &self.readings;
                let lent = self.row_input(place);
                let pinned = |pin: PinState, presence: Presence| {
                    pin == PinState::Pinned && presence == Presence::Listed
                };
                let headline = (self.state.pin == PinState::Pinned).then(|| {
                    PanelItem::new(self.icon_view(config))
                        .value(self.headline_view(config, clock, place))
                        .group_view(&self.state, config)
                });
                let rows = [
                    pinned(self.dictation_phase.state.effective_pin(), Presence::Listed).then(
                        || {
                            self.dictation_phase
                                .view(config, clock, lent)
                                .map(VoiceDictationMessage::DictationPhase)
                        },
                    ),
                    pinned(
                        self.interface_mismatch.state.effective_pin(),
                        self.interface_mismatch.presence(),
                    )
                    .then(|| {
                        self.interface_mismatch
                            .view(config, clock, place)
                            .map(VoiceDictationMessage::InterfaceMismatch)
                    }),
                    pinned(
                        self.pipeline_stage.state.effective_pin(),
                        self.pipeline_stage.presence(&readings.dictation),
                    )
                    .then(|| {
                        self.pipeline_stage
                            .view(config, clock, place)
                            .map(VoiceDictationMessage::PipelineStage)
                    }),
                    pinned(
                        self.speech_runtime.state.effective_pin(),
                        self.speech_runtime.presence(),
                    )
                    .then(|| {
                        self.speech_runtime
                            .view(config, clock, lent)
                            .map(VoiceDictationMessage::SpeechRuntime)
                    }),
                    pinned(
                        self.speech_model.state.effective_pin(),
                        self.speech_model.presence(readings),
                    )
                    .then(|| {
                        self.speech_model
                            .view(config, clock, lent)
                            .map(VoiceDictationMessage::SpeechModel)
                    }),
                    pinned(
                        self.runtime_configuration.state.effective_pin(),
                        self.runtime_configuration.presence(readings),
                    )
                    .then(|| {
                        self.runtime_configuration
                            .view(config, clock, lent)
                            .map(VoiceDictationMessage::RuntimeConfiguration)
                    }),
                    pinned(
                        self.inference_hardware.state.effective_pin(),
                        self.inference_hardware.presence(readings),
                    )
                    .then(|| {
                        self.inference_hardware
                            .view(config, clock, lent)
                            .map(VoiceDictationMessage::InferenceHardware)
                    }),
                    pinned(
                        self.output_problems.state.effective_pin(),
                        self.output_problems.presence(),
                    )
                    .then(|| {
                        self.output_problems
                            .view(config, clock, place)
                            .map(VoiceDictationMessage::OutputProblems)
                    }),
                ];
                Row::with_children(headline.into_iter().chain(rows.into_iter().flatten()))
                    .align_y(Alignment::Center)
                    .into()
            }
            NodePlace::Handle(_) => row![
                self.icon_view(config),
                self.headline_view(config, clock, place)
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn update(
        &mut self,
        message: VoiceDictationMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<VoiceDictationMessage> {
        match message {
            VoiceDictationMessage::Dictation(delivery) => {
                let previous_phase = self
                    .readings
                    .dictation
                    .get()
                    .map(|dictation| dictation.phase.clone());
                self.readings.dictation.receive(delivery, clock);
                let Some(current) = self.readings.dictation.get() else {
                    return NodeAction::None;
                };
                let raised = self
                    .dictation_phase
                    .state
                    .raised(
                        DictationPhaseSwitch::alert(current),
                        &self.dictation_phase.name(),
                        config,
                        clock,
                    )
                    .map(VoiceDictationMessage::DictationPhase);
                let Some(previous) = previous_phase else {
                    return raised;
                };
                NodeAction::Batch(
                    dictation_notices(
                        &previous,
                        &current.phase,
                        &config.panel_menus.media.voice_dictation.sounds,
                    )
                    .into_iter()
                    .map(NodeAction::Notify)
                    .chain([raised])
                    .collect(),
                )
            }
            VoiceDictationMessage::Engine(delivery) => {
                self.readings.engine.receive(delivery, clock);
                let Some(speech) = self.readings.engine.get() else {
                    return NodeAction::None;
                };
                self.speech_model
                    .state
                    .raised(
                        SpeechModel::alert(speech),
                        &self.speech_model.name(),
                        config,
                        clock,
                    )
                    .map(VoiceDictationMessage::SpeechModel)
            }
            VoiceDictationMessage::ModelCard(delivery) => {
                self.readings.model_card.receive(delivery, clock);
                NodeAction::None
            }
            VoiceDictationMessage::DictationPhase(message) => self
                .dictation_phase
                .update(message, config, clock)
                .map(VoiceDictationMessage::DictationPhase),
            VoiceDictationMessage::InterfaceMismatch(message) => self
                .interface_mismatch
                .update(message, config, clock)
                .map(VoiceDictationMessage::InterfaceMismatch),
            VoiceDictationMessage::PipelineStage(message) => self
                .pipeline_stage
                .update(message, config, clock)
                .map(VoiceDictationMessage::PipelineStage),
            VoiceDictationMessage::SpeechRuntime(message) => self
                .speech_runtime
                .update(message, config, clock)
                .map(VoiceDictationMessage::SpeechRuntime),
            VoiceDictationMessage::SpeechModel(message) => self
                .speech_model
                .update(message, config, clock)
                .map(VoiceDictationMessage::SpeechModel),
            VoiceDictationMessage::RuntimeConfiguration(message) => self
                .runtime_configuration
                .update(message, config, clock)
                .map(VoiceDictationMessage::RuntimeConfiguration),
            VoiceDictationMessage::InferenceHardware(message) => self
                .inference_hardware
                .update(message, config, clock)
                .map(VoiceDictationMessage::InferenceHardware),
            VoiceDictationMessage::OutputProblems(message) => self
                .output_problems
                .update(message, config, clock)
                .map(VoiceDictationMessage::OutputProblems),
            VoiceDictationMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                self.session_bus.adopt(&message);

                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![restored, self.to_rows(&message, config, clock)])
            }
            VoiceDictationMessage::State(message) => {
                self.session_bus.adopt(&message);

                let changed = self.state.update(message);
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.to_rows(&inherit, config, clock)])
            }
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<VoiceDictationMessage> {
        let engine_readers_live = [
            self.speech_runtime.state.liveness(),
            self.speech_model.state.liveness(),
            self.runtime_configuration.state.liveness(),
            self.inference_hardware.state.liveness(),
        ]
        .iter()
        .any(|liveness| *liveness != Liveness::Closed);
        let engine_feed = if engine_readers_live {
            NodeFeed::on_bus::<NotulistEngine, _>(
                &self.session_bus,
                |bus, ()| bus,
                VoiceDictationMessage::Engine,
            )
            .subscription()
        } else {
            Subscription::none()
        };
        let model_card_feed = match self.speech_model.state.liveness() {
            Liveness::Open => match self.readings.model_repository() {
                Some(repository) => NodeFeed::snapshot_feed::<HuggingFaceModelCard>(
                    repository,
                    VoiceDictationMessage::ModelCard,
                )
                .subscription(),
                None => Subscription::none(),
            },
            Liveness::Pinned | Liveness::Watched | Liveness::Closed => Subscription::none(),
        };
        Subscription::batch([
            NodeFeed::on_bus::<NotulistDictation, _>(
                &self.session_bus,
                |bus, ()| bus,
                VoiceDictationMessage::Dictation,
            )
            .subscription(),
            engine_feed,
            model_card_feed,
            self.interface_mismatch
                .subscription(config)
                .map(VoiceDictationMessage::InterfaceMismatch),
            self.pipeline_stage
                .subscription(config)
                .map(VoiceDictationMessage::PipelineStage),
            self.speech_runtime
                .subscription(config)
                .map(VoiceDictationMessage::SpeechRuntime),
            self.output_problems
                .subscription(config)
                .map(VoiceDictationMessage::OutputProblems),
        ])
    }
}
