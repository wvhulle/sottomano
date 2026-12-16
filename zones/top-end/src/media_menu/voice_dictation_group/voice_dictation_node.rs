use corredo::{
    engagement::Engagement,
    popovers::{MenuRow, MenuRowContent, MenuRowEmphasis},
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, Liveness, NodeAction, NodeStateMessage, PanelItem, PanelNode,
    PinState, Presence,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{pushed_subscription, read_once_subscription},
        clock::Clock,
    },
    shell_theme::menu_row_metrics::menu_metrics,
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

impl VoiceDictationGroup {
    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<VoiceDictationMessage> {
        NodeAction::Batch(vec![
            self.dictation_phase
                .update(
                    DictationPhaseMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(VoiceDictationMessage::DictationPhase),
            self.interface_mismatch
                .update(
                    InterfaceMismatchMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(VoiceDictationMessage::InterfaceMismatch),
            self.pipeline_stage
                .update(
                    PipelineStageMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(VoiceDictationMessage::PipelineStage),
            self.speech_runtime
                .update(
                    SpeechRuntimeMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(VoiceDictationMessage::SpeechRuntime),
            self.speech_model
                .update(message.clone(), config, clock, &self.state)
                .map(VoiceDictationMessage::SpeechModel),
            self.runtime_configuration
                .update(message.clone(), config, clock, &self.state)
                .map(VoiceDictationMessage::RuntimeConfiguration),
            self.inference_hardware
                .update(message.clone(), config, clock, &self.state)
                .map(VoiceDictationMessage::InferenceHardware),
            self.output_problems
                .update(
                    OutputProblemsMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(VoiceDictationMessage::OutputProblems),
        ])
    }
}

impl PanelNode for VoiceDictationGroup {
    type Message = VoiceDictationMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, VoiceDictationMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| VoiceDictationGroup::icon_view(config))
                    .value(self.headline_view(
                        config,
                        clock,
                        DrawPlacement::Handle(Engagement::default()),
                    ))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let row_input = self.row_input();
                let lent = self.row_input();
                let pinned = |pin: PinState, presence: Presence| {
                    pin == PinState::Pinned && presence == Presence::Listed
                };
                let headline = (self.state.pin == PinState::Pinned).then(|| {
                    PanelItem::new(VoiceDictationGroup::icon_view(config))
                        .value(self.headline_view(config, clock, placement))
                        .group_view(&self.state, config)
                });
                let rows = [
                    pinned(
                        self.dictation_phase.state.effective_pin(&self.state),
                        Presence::Listed,
                    )
                    .then(|| {
                        self.dictation_phase
                            .view(config, clock, placement, lent, &self.state)
                            .map(VoiceDictationMessage::DictationPhase)
                    }),
                    pinned(
                        self.interface_mismatch.state.effective_pin(&self.state),
                        self.interface_mismatch.presence(),
                    )
                    .then(|| {
                        self.interface_mismatch
                            .view(config, clock, placement, (), &self.state)
                            .map(VoiceDictationMessage::InterfaceMismatch)
                    }),
                    pinned(
                        self.pipeline_stage.state.effective_pin(&self.state),
                        self.pipeline_stage.presence(row_input.dictation),
                    )
                    .then(|| {
                        self.pipeline_stage
                            .view(config, clock, placement, (), &self.state)
                            .map(VoiceDictationMessage::PipelineStage)
                    }),
                    pinned(
                        self.speech_runtime.state.effective_pin(&self.state),
                        self.speech_runtime.presence(),
                    )
                    .then(|| {
                        self.speech_runtime
                            .view(config, clock, placement, lent, &self.state)
                            .map(VoiceDictationMessage::SpeechRuntime)
                    }),
                    pinned(
                        self.speech_model.state.effective_pin(&self.state),
                        self.presence_of_speech_model(),
                    )
                    .then(|| {
                        self.speech_model
                            .view(config, clock, placement, lent, &self.state)
                            .map(VoiceDictationMessage::SpeechModel)
                    }),
                    pinned(
                        self.runtime_configuration.state.effective_pin(&self.state),
                        self.presence_of_runtime_configuration(),
                    )
                    .then(|| {
                        self.runtime_configuration
                            .view(config, clock, placement, lent, &self.state)
                            .map(VoiceDictationMessage::RuntimeConfiguration)
                    }),
                    pinned(
                        self.inference_hardware.state.effective_pin(&self.state),
                        self.presence_of_inference_hardware(),
                    )
                    .then(|| {
                        self.inference_hardware
                            .view(config, clock, placement, lent, &self.state)
                            .map(VoiceDictationMessage::InferenceHardware)
                    }),
                    pinned(
                        self.output_problems.state.effective_pin(&self.state),
                        self.output_problems.presence(),
                    )
                    .then(|| {
                        self.output_problems
                            .view(config, clock, placement, (), &self.state)
                            .map(VoiceDictationMessage::OutputProblems)
                    }),
                ];
                Row::with_children(headline.into_iter().chain(rows.into_iter().flatten()))
                    .align_y(Alignment::Center)
                    .into()
            }
            DrawPlacement::Handle(_) => row![
                VoiceDictationGroup::icon_view(config),
                self.headline_view(config, clock, placement)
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
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<VoiceDictationMessage> {
        match message {
            VoiceDictationMessage::Dictation(delivery) => {
                let previous_phase = self
                    .dictation
                    .get()
                    .map(|dictation| dictation.phase.clone());
                self.dictation.receive_pushed(delivery);
                let Some(current) = self.dictation.get() else {
                    return NodeAction::None;
                };
                let raised = self
                    .dictation_phase
                    .state
                    .raised(
                        &DictationPhaseSwitch::alert(current),
                        &self.dictation_phase.name(),
                        config,
                        clock,
                        &self.state,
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
                self.engine.receive_pushed(delivery);
                match self.row_input().model_repository() {
                    Some(_) => self.model_card.inputs_found(),
                    None => self.model_card.inputs_missing(),
                }
                let Some(speech) = self.engine.get() else {
                    return NodeAction::None;
                };
                self.speech_model
                    .state
                    .raised(
                        &SpeechModel::alert(speech),
                        &self.speech_model.name(),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(VoiceDictationMessage::SpeechModel)
            }
            VoiceDictationMessage::ModelCard(delivery) => {
                self.model_card.receive_read_once(delivery);
                NodeAction::None
            }
            VoiceDictationMessage::DictationPhase(message) => self
                .dictation_phase
                .update(message, config, clock, &self.state)
                .map(VoiceDictationMessage::DictationPhase),
            VoiceDictationMessage::InterfaceMismatch(message) => self
                .interface_mismatch
                .update(message, config, clock, &self.state)
                .map(VoiceDictationMessage::InterfaceMismatch),
            VoiceDictationMessage::PipelineStage(message) => self
                .pipeline_stage
                .update(message, config, clock, &self.state)
                .map(VoiceDictationMessage::PipelineStage),
            VoiceDictationMessage::SpeechRuntime(message) => self
                .speech_runtime
                .update(message, config, clock, &self.state)
                .map(VoiceDictationMessage::SpeechRuntime),
            VoiceDictationMessage::SpeechModel(message) => self
                .speech_model
                .update(message, config, clock, &self.state)
                .map(VoiceDictationMessage::SpeechModel),
            VoiceDictationMessage::RuntimeConfiguration(message) => self
                .runtime_configuration
                .update(message, config, clock, &self.state)
                .map(VoiceDictationMessage::RuntimeConfiguration),
            VoiceDictationMessage::InferenceHardware(message) => self
                .inference_hardware
                .update(message, config, clock, &self.state)
                .map(VoiceDictationMessage::InferenceHardware),
            VoiceDictationMessage::OutputProblems(message) => self
                .output_problems
                .update(message, config, clock, &self.state)
                .map(VoiceDictationMessage::OutputProblems),
            VoiceDictationMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.session_bus.adopt(&message);

                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            VoiceDictationMessage::State(message) => {
                self.session_bus.adopt(&message);

                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<VoiceDictationMessage> {
        let engine_readers_live = [
            self.speech_runtime.state.liveness(&self.state),
            self.speech_model.state.liveness(&self.state),
            self.runtime_configuration.state.liveness(&self.state),
            self.inference_hardware.state.liveness(&self.state),
        ]
        .iter()
        .any(|liveness| *liveness != Liveness::Closed);
        let engine_feed = if engine_readers_live {
            self.session_bus
                .subscription(pushed_subscription::<NotulistEngine>)
                .map(VoiceDictationMessage::Engine)
        } else {
            Subscription::none()
        };
        let model_card_feed = match self.speech_model.state.liveness(&self.state) {
            Liveness::Open => match self.row_input().model_repository() {
                Some(repository) => read_once_subscription::<HuggingFaceModelCard>(repository)
                    .map(VoiceDictationMessage::ModelCard),
                None => Subscription::none(),
            },
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        };
        Subscription::batch([
            self.session_bus
                .subscription(pushed_subscription::<NotulistDictation>)
                .map(VoiceDictationMessage::Dictation),
            engine_feed,
            model_card_feed,
            self.interface_mismatch
                .subscription(config, &self.state)
                .map(VoiceDictationMessage::InterfaceMismatch),
            self.pipeline_stage
                .subscription(config, &self.state)
                .map(VoiceDictationMessage::PipelineStage),
            self.speech_runtime
                .subscription(config, &self.state)
                .map(VoiceDictationMessage::SpeechRuntime),
            self.output_problems
                .subscription(config, &self.state)
                .map(VoiceDictationMessage::OutputProblems),
        ])
    }
}
