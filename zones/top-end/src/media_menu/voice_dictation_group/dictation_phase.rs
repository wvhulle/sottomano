use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::Element;
use notulist_dictation_proxy::{
    BoundKey, Dictation6Proxy, DictationError, DictationPhase, KeyGesture, MicrophoneOpenError,
    MicrophoneSilence,
};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState,
        NodeAction, NodeGesture, NodeGestures, NodeStateMessage, NodeValue, PanelItem, PanelNode,
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        MouseGesture,
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    Source,
    system_protocol_clients::dbus_desktop_buses::SessionBus,
    voice_dictation_input::notulist_dbus_dictation::{NotulistDictation, NotulistDictationSource},
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{DICTATION_GLYPH, VoiceRowFromParent, speech_model::model_load_error_rows};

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

#[must_use]
pub fn press_does(dictation: &NotulistDictation) -> &'static str {
    match dictation.phase {
        DictationPhase::Listening => "stop listening and finish the transcript",
        DictationPhase::OpeningMicrophone => "cancel before the microphone opens",
        DictationPhase::LoadingModel => "wait for the speech model to load",
        DictationPhase::Idle | DictationPhase::Finishing | DictationPhase::StoppedByError(_) => {
            "start dictating at the cursor"
        }
    }
}

pub fn notulist_dictation_section(dictation: &NotulistDictation) -> SectionBody {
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

pub struct DictationPhaseSwitch {
    pub session_bus: BusLink<SessionBus>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum DictationPhaseMessage {
    ToggleRecording,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for DictationPhaseMessage {
    fn from(message: NodeStateMessage) -> Self {
        DictationPhaseMessage::State(message)
    }
}

const fn phase_look(phase: &DictationPhase) -> StatusLook {
    match phase {
        DictationPhase::Idle => StatusLook {
            activity: Activity::On,
            severity: Severity::Normal,
        },
        DictationPhase::Listening => StatusLook {
            activity: Activity::On,
            severity: Severity::Good,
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

impl DictationPhaseSwitch {
    pub fn alert(dictation: &NotulistDictation) -> NodeAlert<DictationPhaseMessage> {
        NodeAlert::from(phase_look(&dictation.phase))
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        input: VoiceRowFromParent<'node>,
    ) -> Element<'node, DictationPhaseMessage> {
        NodeValue::from(input.dictation).view(config, |_| {
            self.gestures(config, input).power_glyph().view(config)
        })
    }
}

impl PanelNode for DictationPhaseSwitch {
    type Message = DictationPhaseMessage;
    type FromParent<'parent> = VoiceRowFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, DictationPhaseMessage> {
        fn icon_view<'node>(
            config: &Config,
            row_input: VoiceRowFromParent<'_>,
        ) -> Element<'node, DictationPhaseMessage> {
            let size = config.theme.font.icon_size_px;
            match row_input.dictation.get() {
                Some(dictation) => status_glyph(
                    IconGlyph::from(phase_glyph(&dictation.phase)),
                    phase_look(&dictation.phase),
                    size,
                ),
                None => IconGlyph::from(DICTATION_GLYPH).view(size, text_color),
            }
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| icon_view(config, from_parent))
                        .value(self.value_view(config, from_parent))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, from_parent))
                .value(self.value_view(config, from_parent))
                .pressed_by(self.gestures(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, from_parent),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, DictationPhaseMessage> {
        let Some(dictation) = from_parent.dictation.get() else {
            return NodeGestures::default();
        };
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: Cow::Borrowed(press_does(dictation)),
                response: GestureResponse::Switches {
                    position: SwitchPosition::from(dictation),
                    message: DictationPhaseMessage::ToggleRecording,
                },
            }],
        }
    }

    fn update(
        &mut self,
        message: DictationPhaseMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<DictationPhaseMessage> {
        match message {
            DictationPhaseMessage::ToggleRecording => {
                let BusLink::Connected(session_bus) = &self.session_bus else {
                    return NodeAction::None;
                };
                let session_bus = session_bus.connection.clone();
                logged_failure_task("notulist toggle recording".to_owned(), async move {
                    Dictation6Proxy::new(&session_bus).await?.toggle().await
                })
                .into()
            }
            DictationPhaseMessage::State(message) => {
                self.session_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }
}

impl CardedNode for DictationPhaseSwitch {
    fn name(&self) -> NodeName {
        NodeName::fixed(NotulistDictationSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let row_input = from_parent;
        let sections = { row_input.dictation.section(notulist_dictation_section) };
        self.gestures(config, from_parent).hover_card([sections])
    }
}
