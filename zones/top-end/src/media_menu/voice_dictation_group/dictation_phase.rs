use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
    theming::text_color,
};
use iced::Element;
use notulist_dictation_proxy::{
    BoundKey, DictationError, DictationPhase, KeyGesture, MicrophoneOpenError, MicrophoneSilence,
};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildEvent, ChildState, GestureResponse, IndicatorNode, NodeAction, NodeGestures,
        NodeValue, PressStates, SectionNode,
        panel_node::PanelNode,
        press_states::{PressNode, PressOffer},
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_keys::voice_dictation_indicators::VoiceDictationIndicatorKey,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    Source,
    voice_dictation_input::notulist_dbus_dictation::{NotulistDictation, NotulistDictationSource},
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    VoiceDictationGroup, VoiceDictationReadings, VoiceIndicatorMessage,
    speech_model::model_load_error_rows,
};

const fn phase_text(phase: &DictationPhase) -> &'static str {
    match phase {
        DictationPhase::LoadingModel => "loading the speech model",
        DictationPhase::Idle => "ready",
        DictationPhase::OpeningMicrophone => "opening the microphone",
        DictationPhase::Listening => "listening and typing as you speak",
        DictationPhase::Finishing => "finishing the transcript",
        DictationPhase::StoppedByError(_) => "stopped by an error",
    }
}

fn notulist_dictation_section(dictation: &NotulistDictation) -> SectionBody {
    let phase_indicator = LabeledValue::new("Dictation", phase_text(&dictation.phase));
    let error_rows = match &dictation.phase {
        DictationPhase::StoppedByError(dictation_error) => dictation_error_rows(dictation_error),
        DictationPhase::LoadingModel
        | DictationPhase::Idle
        | DictationPhase::OpeningMicrophone
        | DictationPhase::Listening
        | DictationPhase::Finishing => Vec::new(),
    };
    SectionBody::from(dictionary_table(
        [phase_indicator]
            .into_iter()
            .chain(error_rows)
            .chain(shortcut_hint_rows(dictation)),
    ))
}

fn bound_key_text(bound_key: &BoundKey) -> String {
    match bound_key {
        BoundKey::Combination(key_combination) => key_combination
            .modifiers
            .iter()
            .map(|modifier| format!("{modifier:?}"))
            .chain([key_combination.key.to_uppercase()])
            .collect::<Vec<_>>()
            .join("+"),
        BoundKey::DescribedByPortal {
            trigger_description,
        } => trigger_description.clone(),
    }
}

const fn gesture_text(gesture: KeyGesture) -> &'static str {
    match gesture {
        KeyGesture::Tap => "tap",
        KeyGesture::Hold => "hold",
        KeyGesture::Release => "release",
    }
}

fn shortcut_hint_rows(dictation: &NotulistDictation) -> Vec<LabeledValue> {
    dictation
        .shortcut_hints
        .iter()
        .filter_map(|hint| {
            let binding = dictation
                .bound_shortcuts
                .iter()
                .find(|binding| binding.shortcut == hint.shortcut)?;
            Some(LabeledValue::new(
                format!(
                    "{} {}",
                    gesture_text(hint.gesture),
                    bound_key_text(&binding.bound_key)
                ),
                hint.action.to_string(),
            ))
        })
        .collect()
}

fn dictation_error_rows(dictation_error: &DictationError) -> Vec<LabeledValue> {
    let problem_indicator = LabeledValue::new("Problem", dictation_error.kind().short_label());
    let field_rows = match dictation_error {
        DictationError::MicrophoneCouldNotOpen(open_error) => {
            microphone_open_error_rows(open_error)
        }
        DictationError::MicrophoneDisconnectedMidSession { device } => {
            vec![LabeledValue::new("Device", device.clone())]
        }
        DictationError::MicrophoneDeliveredSilence(
            MicrophoneSilence::OnlyZeroSamplesDelivered { samples },
        ) => vec![LabeledValue::new("Zero samples", Quantity::count(*samples))],
        DictationError::MicrophoneDeliveredSilence(MicrophoneSilence::NoSamplesDelivered)
        | DictationError::TranscriptionPassInterrupted(_) => Vec::new(),
        DictationError::SpeechModelUnavailable(load_error) => {
            return [problem_indicator]
                .into_iter()
                .chain(model_load_error_rows(load_error))
                .collect();
        }
    };
    [problem_indicator]
        .into_iter()
        .chain(field_rows)
        .chain([LabeledValue::new("Details", dictation_error.to_string())])
        .collect()
}

fn microphone_open_error_rows(open_error: &MicrophoneOpenError) -> Vec<LabeledValue> {
    match open_error {
        MicrophoneOpenError::ConfiguredMicrophoneNotFound {
            requested,
            available,
        } => vec![
            LabeledValue::new("Requested", requested.clone()),
            LabeledValue::new("Available", available.join(", ")),
        ],
        MicrophoneOpenError::NoUsableInputFormat { device }
        | MicrophoneOpenError::InputStreamNotOpened { device }
        | MicrophoneOpenError::InputStreamNotStarted { device } => {
            vec![LabeledValue::new("Device", device.clone())]
        }
        MicrophoneOpenError::SampleFormatUnsupported {
            device,
            sample_format,
        } => vec![
            LabeledValue::new("Device", device.clone()),
            LabeledValue::new("Sample format", sample_format.clone()),
        ],
        MicrophoneOpenError::NoDefaultMicrophoneAvailable
        | MicrophoneOpenError::InputDeviceListUnavailable
        | MicrophoneOpenError::AudioServerUnreachable
        | MicrophoneOpenError::CaptureThreadStoppedEarly
        | MicrophoneOpenError::ReplayWavFileUnreadable
        | MicrophoneOpenError::ReplayPlaybackSpeedInvalid => Vec::new(),
    }
}

const fn phase_look(phase: &DictationPhase) -> StatusLook {
    match phase {
        DictationPhase::Idle | DictationPhase::Listening => StatusLook {
            activity: Activity::On,
            severity: Severity::Normal,
        },
        DictationPhase::LoadingModel
        | DictationPhase::OpeningMicrophone
        | DictationPhase::Finishing => StatusLook {
            activity: Activity::Pending,
            severity: Severity::Normal,
        },
        DictationPhase::StoppedByError(_) => StatusLook {
            activity: Activity::Off,
            severity: Severity::Critical,
        },
    }
}

const fn phase_glyph(phase: &DictationPhase) -> Phosphor {
    match phase {
        DictationPhase::LoadingModel | DictationPhase::OpeningMicrophone => {
            Phosphor::HourglassMedium(Weight::Regular)
        }
        DictationPhase::Idle => Phosphor::Microphone(Weight::Regular),
        DictationPhase::Listening => Phosphor::Record(Weight::Regular),
        DictationPhase::Finishing => Phosphor::CursorText(Weight::Regular),
        DictationPhase::StoppedByError(_) => Phosphor::MicrophoneSlash(Weight::Regular),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DictationPress {
    Start,
    CancelOpening,
    Stop,
    AwaitModel,
}

impl From<&NotulistDictation> for DictationPress {
    fn from(dictation: &NotulistDictation) -> Self {
        match dictation.phase {
            DictationPhase::Listening => DictationPress::Stop,
            DictationPhase::OpeningMicrophone => DictationPress::CancelOpening,
            DictationPhase::LoadingModel => DictationPress::AwaitModel,
            DictationPhase::Idle
            | DictationPhase::Finishing
            | DictationPhase::StoppedByError(_) => DictationPress::Start,
        }
    }
}

fn toggling_press(does: &'static str) -> Vec<PressNode<DictationPhaseSwitch, DictationPress>> {
    vec![PressNode {
        gesture: MouseGesture::LeftClick,
        does,
        respond: |_node, _press, input, _config| match input.dictation.get() {
            Some(dictation) => GestureResponse::Switches {
                position: SwitchPosition::from(dictation),
                message: VoiceIndicatorMessage::ToggleRecording,
            },
            None => GestureResponse::Sends(VoiceIndicatorMessage::ToggleRecording),
        },
    }]
}

pub struct DictationPhaseSwitch {
    pub state: ChildState,
    pub sections: BTreeMap<DictationPhaseSection, SectionNode<DictationPhaseSwitch>>,
    pub press_states: PressStates<DictationPhaseSwitch, DictationPress>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DictationPhaseSection {
    Dictation,
}

impl Default for DictationPhaseSwitch {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            press_states: PressStates {
                current: |_node, input| match input.dictation.get() {
                    Some(dictation) => PressOffer::Offered(DictationPress::from(dictation)),
                    None => PressOffer::Unoffered,
                },
                presses: BTreeMap::from([
                    (
                        DictationPress::Start,
                        toggling_press("start dictating at the cursor"),
                    ),
                    (
                        DictationPress::CancelOpening,
                        toggling_press("cancel before the microphone opens"),
                    ),
                    (
                        DictationPress::Stop,
                        toggling_press("stop listening and finish the transcript"),
                    ),
                    (
                        DictationPress::AwaitModel,
                        toggling_press("wait for the speech model to load"),
                    ),
                ]),
            },
            sections: BTreeMap::from([(
                DictationPhaseSection::Dictation,
                SectionNode::<DictationPhaseSwitch>::listed(
                    NotulistDictationSource::NAME,
                    |_node, input, _config, _clock| {
                        input.dictation.section(notulist_dictation_section)
                    },
                ),
            )]),
        }
    }
}

impl Display for DictationPhaseSwitch {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        VoiceDictationIndicatorKey::DictationPhase.fmt(formatter)
    }
}

impl Index<DictationPhaseSection> for DictationPhaseSwitch {
    type Output = SectionNode<DictationPhaseSwitch>;

    fn index(&self, section: DictationPhaseSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for DictationPhaseSwitch {
    type ChildKey = DictationPhaseSection;
    type Child = SectionNode<DictationPhaseSwitch>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent VoiceDictationReadings;
    type Message = VoiceIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = DictationPhaseSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<VoiceDictationGroup> for DictationPhaseSwitch {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::UserSound(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: &'node VoiceDictationReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, VoiceIndicatorMessage> {
        let size = config.theme.font.icon_size_px;
        match input.dictation.get() {
            Some(dictation) => status_glyph(
                IconGlyph::from(phase_glyph(&dictation.phase)),
                phase_look(&dictation.phase),
                size,
            ),
            None => self.node_glyph().view(size, text_color),
        }
    }
    fn value<'node>(
        &'node self,
        input: &'node VoiceDictationReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, VoiceIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&input.dictation).view(config, |_| {
            self.press_states
                .offered(self, input, config)
                .power_glyph()
                .view(config)
        }))
    }

    fn gestures<'node>(
        &'node self,
        input: &'node VoiceDictationReadings,
        config: &'node Config,
    ) -> NodeGestures<'node, VoiceIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }

    fn reading_changed(
        &mut self,
        input: &VoiceDictationReadings,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<VoiceIndicatorMessage>> {
        match input.dictation.get() {
            Some(dictation) => self.state.indicator_mut().observed(
                phase_look(&dictation.phase).severity,
                config,
                clock,
            ),
            None => NodeAction::None,
        }
    }
}
