mod dictation_notices;
mod dictation_phase_indicator;
mod inference_hardware_indicator;
mod interface_mismatch_indicator;
mod output_problems_indicator;
mod pipeline_stage_indicator;
mod runtime_configuration_indicator;
mod runtime_switch_indicator;
mod speech_model_indicator;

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
    hover_cards::hover_fetched_snapshot::HoverFetchedSnapshot,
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
use sottomano_toml_config::{Config, event_sounds::DictationSounds};

use crate::group_indicators::{
    group_notices::GroupUpdate,
    indicator_group_content::{
        IndicatorGroupContent, IndicatorGroupExpansion, IndicatorGroupExpansionMessage,
        IndicatorListing,
    },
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
    model_card: HoverFetchedSnapshot<HuggingFaceModelCard>,
    runtime: UnitSwitch,
    expansion: IndicatorGroupExpansion,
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

#[derive(Debug, Clone)]
pub enum VoiceDictationInteraction {
    ToggleRecording,
    RuntimePressed,
    Expansion(IndicatorGroupExpansionMessage),
    StartModelCardFetch(String),
    StopHoverFetches,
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
            model_card: HoverFetchedSnapshot::default(),
            runtime: UnitSwitch::new(dictation_unit, SPEECH_RUNTIME),
            expansion: IndicatorGroupExpansion::default(),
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

    fn refreshed_from(source: VoiceDictationSource) -> VoiceDictationInteraction {
        VoiceDictationInteraction::OnBuses(VoiceDictationBusRequest::Refresh(source))
    }

    pub fn collapse(&mut self) {
        self.expansion.collapse();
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
        config: &Config,
        clock: Clock,
    ) -> Task<VoiceDictationMessage> {
        match interaction {
            VoiceDictationInteraction::ToggleRecording => logged_failure_task(
                "notulist toggle recording".to_owned(),
                send_dictation_command(DictationCommand::Toggle),
            ),
            VoiceDictationInteraction::RuntimePressed => {
                self.runtime.press().map(VoiceDictationMessage::Runtime)
            }
            VoiceDictationInteraction::Expansion(expansion_message) => {
                self.expansion.update(expansion_message);
                Task::none()
            }
            VoiceDictationInteraction::StartModelCardFetch(repository) => {
                self.model_card.start_hover_fetch(
                    repository,
                    VoiceDictationMessage::ModelCardFetched,
                    config,
                    clock,
                )
            }
            VoiceDictationInteraction::StopHoverFetches => {
                self.model_card.stop();
                Task::none()
            }
            VoiceDictationInteraction::OnBuses(_) => Task::none(),
        }
    }

    pub fn group_content(&self) -> IndicatorGroupContent<'_> {
        let headline_indicator = self.dictation_headline();
        IndicatorGroupContent::expandable(
            IndicatorGroupFamily::VoiceDictation,
            headline_indicator,
            &self.expansion,
            VoiceDictationInteraction::Expansion,
            move || {
                [
                    self.dictation_listing(),
                    self.interface_mismatch_listing(),
                    self.pipeline_listing(),
                    IndicatorListing::Listed(self.runtime_switch_rows()),
                    self.speech_model_listing(),
                    IndicatorListing::Listed(self.runtime_configuration_rows()),
                    IndicatorListing::Listed(self.inference_hardware_rows()),
                    self.output_problems_listing(),
                ]
                .into_iter()
                .collect()
            },
        )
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
