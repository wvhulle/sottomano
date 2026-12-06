use iced::Element;
use sottomano_surfaces::{
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_toml_config::Config;

use self::{
    dictation_phase_row::DictationPhaseRow, inference_hardware_row::InferenceHardwareRow,
    interface_mismatch_row::InterfaceMismatchRow, output_problems_row::OutputProblemsRow,
    pipeline_stage_row::PipelineStageRow, runtime_configuration_row::RuntimeConfigurationRow,
    runtime_switch_row::RuntimeSwitchRow, speech_model_row::SpeechModelRow,
};
use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
        },
    },
    group_menus::group_menu_state::GroupMenuState,
};
mod dictation_notices;
mod dictation_phase_row;
mod inference_hardware_row;
mod interface_mismatch_row;
mod output_problems_row;
mod pipeline_stage_row;
mod runtime_configuration_row;
mod runtime_switch_row;
mod speech_model_row;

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

    fn refreshed_from(source: VoiceDictationSource) -> VoiceDictationInteraction {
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

#[derive(Clone, Copy)]
pub struct VoiceDictationGroupNode<'model> {
    pub voice_dictation: &'model VoiceDictationGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> VoiceDictationGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::VoiceDictation)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::VoiceDictation.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::sole(
            IndicatorGroupFamily::VoiceDictation,
            self.voice_dictation.dictation_headline(),
        )
    }
}

impl<'model> PanelNode<'model> for VoiceDictationGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let voice_dictation = self.voice_dictation;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        voice_dictation
            .dictation_rows()
            .into_iter()
            .map(|indicator| Box::new(DictationPhaseRow { group, indicator }) as BoxedNode<'model>)
            .chain(
                voice_dictation
                    .interface_mismatch_indicator_rows()
                    .into_iter()
                    .map(|indicator| {
                        Box::new(InterfaceMismatchRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                voice_dictation
                    .pipeline_rows()
                    .into_iter()
                    .map(|indicator| {
                        Box::new(PipelineStageRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                voice_dictation
                    .runtime_switch_rows()
                    .into_iter()
                    .map(|indicator| {
                        Box::new(RuntimeSwitchRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                voice_dictation
                    .speech_model_rows()
                    .into_iter()
                    .map(|indicator| {
                        Box::new(SpeechModelRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                voice_dictation
                    .runtime_configuration_rows()
                    .into_iter()
                    .map(|indicator| {
                        Box::new(RuntimeConfigurationRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                voice_dictation
                    .inference_hardware_rows()
                    .into_iter()
                    .map(|indicator| {
                        Box::new(InferenceHardwareRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                voice_dictation
                    .output_problems_rows()
                    .into_iter()
                    .map(|indicator| {
                        Box::new(OutputProblemsRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(headline_card_sources)
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
