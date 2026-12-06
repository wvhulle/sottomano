use sottomano_surfaces::indicator_group_identity::{IndicatorGroupIdentity, NodeName};
use sottomano_toml_config::Config;

use self::{
    dictation_phase::DictationPhaseSwitch,
    inference_hardware::InferenceHardware,
    interface_mismatch::InterfaceMismatch,
    output_problems::OutputProblems,
    pipeline_stage::PipelineStageNow,
    runtime_configuration::RuntimeConfiguration,
    runtime_switch::speech_runtime_sections::{idle_runtime_glyph, speech_runtime_glyph},
    speech_model::SpeechModel,
};
use crate::group_indicators::{
    indicator_drawing::NodeIcon,
    panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
    unit_switch::{ServiceReadiness, UnitSwitchNode},
};

mod dictation_notices;
mod dictation_phase;
mod inference_hardware;
mod interface_mismatch;
mod output_problems;
mod pipeline_stage;
mod runtime_configuration;
mod runtime_switch;
mod speech_model;

use std::borrow::Cow;

use dictation_notices::dictation_notices;
use iced::{Subscription, Task};
use notulist_client::{DictationCommand, DictationEngine, EngineState};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, logged_failure_task, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_commands::voice_dictation_input::notulist_dictation_commands::send_dictation_command;
use sottomano_system_readings::{
    SnapshotDelivery,
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
    systemd_units_journal::{ScopedSystemdUnit, SystemdUnitScope},
    voice_dictation_input::{
        huggingface_model_card::HuggingFaceModelCard, notulist_dbus_dictation::NotulistDictation,
        notulist_dbus_engine::NotulistEngine,
        notulist_dbus_interface_mismatch::NotulistInterfaceMismatch,
        notulist_dbus_output_problems::NotulistOutputProblems,
        notulist_dbus_pipeline_activity::NotulistPipeline,
    },
};
use sottomano_toml_config::event_sounds::DictationSounds;

use crate::group_indicators::{
    group_notices::GroupUpdate,
    subscribed_snapshot::SubscribedSnapshot,
    toggle_control::SwitchPresses,
    unit_switch::{UnitSwitch, UnitSwitchFace, UnitSwitchMessage},
};

pub(super) const DICTATION_GLYPH: Phosphor = Phosphor::UserSound(Weight::Regular);
const DICTATION_UNIT: &str = "notulist.service";

const SPEECH_RUNTIME: UnitSwitchFace = UnitSwitchFace {
    name: Cow::Borrowed("Speech runtime"),
    icon: Phosphor::Engine(Weight::Regular),
    presses: SwitchPresses {
        turning_on: "load the speech model and the input method so dictation can start",
        turning_off: "stop dictation, unload the speech model and free the GPU",
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceDictationSource {
    InterfaceMismatch,
    Dictation,
    Pipeline,
    Engine,
    OutputProblems,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceDictationBusRequest {
    Refresh(VoiceDictationSource),
}

pub struct VoiceDictationGroup {
    interface_mismatch: SubscribedSnapshot<NotulistInterfaceMismatch>,
    dictation: SubscribedSnapshot<NotulistDictation>,
    engine: SubscribedSnapshot<NotulistEngine>,
    pipeline: SubscribedSnapshot<NotulistPipeline>,
    output_problems: SubscribedSnapshot<NotulistOutputProblems>,
    model_card: SubscribedSnapshot<HuggingFaceModelCard>,
    runtime: UnitSwitch,
}

#[derive(Debug)]
pub enum VoiceDictationMessage {
    InterfaceMismatch(SnapshotDelivery<NotulistInterfaceMismatch>),
    Dictation(SnapshotDelivery<NotulistDictation>),
    Engine(SnapshotDelivery<NotulistEngine>),
    Pipeline(SnapshotDelivery<NotulistPipeline>),
    OutputProblems(SnapshotDelivery<NotulistOutputProblems>),
    ModelCardFetched(SnapshotDelivery<HuggingFaceModelCard>),
    Runtime(UnitSwitchMessage),
}

#[derive(Debug, Clone, Copy)]
pub enum VoiceDictationInteraction {
    ToggleRecording,
    RuntimePressed,
    OnBuses(VoiceDictationBusRequest),
}

impl Default for VoiceDictationGroup {
    fn default() -> Self {
        Self::new()
    }
}

impl VoiceDictationGroup {
    #[must_use]
    pub fn new() -> Self {
        let dictation_unit = ScopedSystemdUnit {
            scope: SystemdUnitScope::UserSession,
            unit_name: DICTATION_UNIT.to_owned(),
        };
        Self {
            interface_mismatch: SubscribedSnapshot::default(),
            dictation: SubscribedSnapshot::default(),
            engine: SubscribedSnapshot::default(),
            pipeline: SubscribedSnapshot::default(),
            output_problems: SubscribedSnapshot::default(),
            model_card: SubscribedSnapshot::default(),
            runtime: UnitSwitch::new(dictation_unit, SPEECH_RUNTIME),
        }
    }

    pub fn subscription(&self, buses: &DesktopBuses) -> Subscription<VoiceDictationMessage> {
        Subscription::batch([
            snapshot_subscription::<NotulistInterfaceMismatch>(buses.clone())
                .map(VoiceDictationMessage::InterfaceMismatch),
            snapshot_subscription::<NotulistDictation>(buses.clone())
                .map(VoiceDictationMessage::Dictation),
            snapshot_subscription::<NotulistEngine>(buses.clone())
                .map(VoiceDictationMessage::Engine),
            snapshot_subscription::<NotulistPipeline>(buses.clone())
                .map(VoiceDictationMessage::Pipeline),
            snapshot_subscription::<NotulistOutputProblems>(buses.clone())
                .map(VoiceDictationMessage::OutputProblems),
            self.runtime
                .subscription(buses)
                .map(VoiceDictationMessage::Runtime),
        ])
    }

    pub fn on_buses(
        request: VoiceDictationBusRequest,
        buses: &DesktopBuses,
    ) -> Task<VoiceDictationMessage> {
        let VoiceDictationBusRequest::Refresh(source) = request;
        match source {
            VoiceDictationSource::InterfaceMismatch => {
                first_delivery::<NotulistInterfaceMismatch>(buses.clone())
                    .map(VoiceDictationMessage::InterfaceMismatch)
            }
            VoiceDictationSource::Dictation => first_delivery::<NotulistDictation>(buses.clone())
                .map(VoiceDictationMessage::Dictation),
            VoiceDictationSource::Pipeline => first_delivery::<NotulistPipeline>(buses.clone())
                .map(VoiceDictationMessage::Pipeline),
            VoiceDictationSource::Engine => {
                first_delivery::<NotulistEngine>(buses.clone()).map(VoiceDictationMessage::Engine)
            }
            VoiceDictationSource::OutputProblems => {
                first_delivery::<NotulistOutputProblems>(buses.clone())
                    .map(VoiceDictationMessage::OutputProblems)
            }
        }
    }

    pub(super) fn refreshed_from(source: VoiceDictationSource) -> VoiceDictationInteraction {
        VoiceDictationInteraction::OnBuses(VoiceDictationBusRequest::Refresh(source))
    }

    pub fn update(
        &mut self,
        msg: VoiceDictationMessage,
        clock: Clock,
        sounds: &DictationSounds,
    ) -> GroupUpdate<VoiceDictationMessage> {
        let task = match msg {
            VoiceDictationMessage::InterfaceMismatch(delivery) => {
                self.interface_mismatch.receive(delivery, clock);
                Task::none()
            }
            VoiceDictationMessage::Dictation(delivery) => {
                let previous_phase = self
                    .dictation
                    .get()
                    .map(|dictation| dictation.phase.clone());
                self.dictation.receive(delivery, clock);
                let quiet = GroupUpdate::from(Task::none());
                let Some(previous) = previous_phase else {
                    return quiet;
                };
                let Some(current) = self.dictation.get() else {
                    return quiet;
                };
                return quiet.with_notices(dictation_notices(&previous, &current.phase, sounds));
            }
            VoiceDictationMessage::Engine(delivery) => {
                self.engine.receive(delivery, clock);
                Task::none()
            }
            VoiceDictationMessage::Pipeline(delivery) => {
                self.pipeline.receive(delivery, clock);
                Task::none()
            }
            VoiceDictationMessage::OutputProblems(delivery) => {
                self.output_problems.receive(delivery, clock);
                Task::none()
            }
            VoiceDictationMessage::ModelCardFetched(delivery) => {
                self.model_card.receive(delivery, clock);
                Task::none()
            }
            VoiceDictationMessage::Runtime(message) => self
                .runtime
                .update(message, clock)
                .map(VoiceDictationMessage::Runtime),
        };
        GroupUpdate::from(task)
    }

    pub fn interact(
        &mut self,
        interaction: VoiceDictationInteraction,
    ) -> Task<VoiceDictationMessage> {
        match interaction {
            VoiceDictationInteraction::ToggleRecording => logged_failure_task(
                "notulist toggle recording".to_owned(),
                send_dictation_command(DictationCommand::Toggle),
            ),
            VoiceDictationInteraction::RuntimePressed => {
                self.runtime.press().map(VoiceDictationMessage::Runtime)
            }
            VoiceDictationInteraction::OnBuses(_) => Task::none(),
        }
    }
}

impl VoiceDictationGroup {
    pub(super) fn loaded_engine(&self) -> Option<&DictationEngine> {
        match &self.engine.get()?.engine {
            EngineState::SpeechModelReady(engine) => Some(engine),
            EngineState::LoadingSpeechModel | EngineState::SpeechModelUnavailable(_) => None,
        }
    }
}

impl<'model> PanelNode<'model> for &'model VoiceDictationGroup {
    type Message = VoiceDictationMessage;
    type Interaction = VoiceDictationInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::VoiceDictation.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::ChatTeardropText(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let voice = *self;
        let readiness = match voice.dictation.get() {
            Some(_) => ServiceReadiness::Serving,
            None => ServiceReadiness::NotYetServing,
        };
        vec![
            ErasedIndicator(DictationPhaseSwitch { voice }).into(),
            ErasedIndicator(InterfaceMismatch { voice }).into(),
            ErasedIndicator(PipelineStageNow { voice }).into(),
            ErasedIndicator(UnitSwitchNode {
                switch: &voice.runtime,
                readiness,
                glyph: voice
                    .loaded_engine()
                    .map_or_else(idle_runtime_glyph, speech_runtime_glyph),
                pressed: VoiceDictationInteraction::RuntimePressed,
                describe: move || voice.runtime_hover_card(),
            })
            .into(),
            ErasedIndicator(SpeechModel { voice }).into(),
            ErasedIndicator(RuntimeConfiguration { voice }).into(),
            ErasedIndicator(InferenceHardware { voice }).into(),
            ErasedIndicator(OutputProblems { voice }).into(),
        ]
    }
}

impl<'model> IndicatorGroup<'model> for &'model VoiceDictationGroup {
    type Headline = ErasedIndicator<DictationPhaseSwitch<'model>>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::VoiceDictation)
    }

    fn headline(&self) -> ErasedIndicator<DictationPhaseSwitch<'model>> {
        ErasedIndicator(DictationPhaseSwitch { voice: self })
    }
}
