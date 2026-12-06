use notulist_client::{DictationError, DictationPhase, MicrophoneOpenError, MicrophoneSilence};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    SnapshotSource, voice_dictation_input::notulist_dbus_dictation::NotulistDictation,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{DICTATION_GLYPH, VoiceDictationGroup, VoiceDictationInteraction};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::NodeIcon,
        panel_node::{Held, Indicator, PanelNode, Press, Refresh},
        toggle_control::SwitchPosition,
    },
    panel_menus::media_menu::voice_dictation_group::{
        VoiceDictationMessage, VoiceDictationSource, speech_model::model_load_error_rows,
    },
};

const fn phase_text(phase: &DictationPhase) -> &'static str {
    match phase {
        DictationPhase::LoadingModel => "loading the speech model",
        DictationPhase::Idle => "ready",
        DictationPhase::Listening => "listening and typing as you speak",
        DictationPhase::Finishing => "finishing the transcript",
        DictationPhase::StoppedByError(_) => "stopped by an error",
    }
}

#[must_use]
pub fn press_does(dictation: &NotulistDictation) -> &'static str {
    match dictation.phase {
        DictationPhase::Listening => "stop listening and finish the transcript",
        DictationPhase::LoadingModel => "wait for the speech model to load",
        DictationPhase::Idle | DictationPhase::Finishing | DictationPhase::StoppedByError(_) => {
            "start dictating at the cursor"
        }
    }
}

impl From<&NotulistDictation> for SwitchPosition {
    fn from(dictation: &NotulistDictation) -> Self {
        match dictation.phase {
            DictationPhase::Listening | DictationPhase::LoadingModel => SwitchPosition::On,
            DictationPhase::Idle
            | DictationPhase::Finishing
            | DictationPhase::StoppedByError(_) => SwitchPosition::Off,
        }
    }
}

pub fn notulist_dictation_hover_card(dictation: &NotulistDictation) -> Vec<Section> {
    let phase_indicator = LabeledValue::new("Dictation", phase_text(&dictation.phase));
    let error_rows = match &dictation.phase {
        DictationPhase::StoppedByError(dictation_error) => dictation_error_rows(dictation_error),
        DictationPhase::LoadingModel
        | DictationPhase::Idle
        | DictationPhase::Listening
        | DictationPhase::Finishing => Vec::new(),
    };
    vec![Section::new(
        "Status",
        dictionary_table([phase_indicator].into_iter().chain(error_rows)),
    )]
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
        | MicrophoneOpenError::CaptureThreadStoppedEarly
        | MicrophoneOpenError::ReplayWavFileUnreadable
        | MicrophoneOpenError::ReplayPlaybackSpeedInvalid => Vec::new(),
    }
}

pub struct DictationPhaseSwitch<'model> {
    pub voice: &'model VoiceDictationGroup,
}

impl<'model> PanelNode<'model> for DictationPhaseSwitch<'model> {
    type Message = VoiceDictationMessage;
    type Interaction = VoiceDictationInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(NotulistDictation::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(
            match self.voice.dictation.get().map(|dictation| &dictation.phase) {
                Some(DictationPhase::LoadingModel) => {
                    Phosphor::HourglassMedium(Weight::Regular).into()
                }
                Some(DictationPhase::Idle) => Phosphor::Microphone(Weight::Regular).into(),
                Some(DictationPhase::Listening) => Phosphor::Record(Weight::Regular).into(),
                Some(DictationPhase::Finishing) => Phosphor::CursorText(Weight::Regular).into(),
                Some(DictationPhase::StoppedByError(_)) => {
                    Phosphor::MicrophoneSlash(Weight::Regular).into()
                }
                None => DICTATION_GLYPH.into(),
            },
        )
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.voice
            .dictation
            .sections_described_by(notulist_dictation_hover_card)
    }
}

impl<'model> Indicator<'model> for DictationPhaseSwitch<'model> {
    type Reading = NotulistDictation;

    fn reading(&self) -> Held<'model, NotulistDictation> {
        Held::from(&self.voice.dictation)
    }

    fn alert(
        &self,
        dictation: &'model NotulistDictation,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(
            NotulistDictation::NAME,
            match dictation.phase {
                DictationPhase::Idle => StatusLook::default(),
                DictationPhase::Listening => StatusLook {
                    severity: Severity::Good,
                    ..StatusLook::default()
                },
                DictationPhase::LoadingModel | DictationPhase::Finishing => StatusLook {
                    activity: Activity::Pending,
                    ..StatusLook::default()
                },
                DictationPhase::StoppedByError(_) => StatusLook {
                    activity: Activity::Off,
                    severity: Severity::Critical,
                },
            },
        )
    }

    fn pressed(
        &self,
        dictation: &'model NotulistDictation,
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, VoiceDictationInteraction> {
        match gesture {
            MouseGesture::LeftClick => Press::Switches {
                position: SwitchPosition::from(dictation),
                does: press_does(dictation),
                interaction: VoiceDictationInteraction::ToggleRecording,
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }

    fn refresh(
        &self,
        _config: &Config,
    ) -> Refresh<VoiceDictationMessage, VoiceDictationInteraction> {
        Refresh::Interaction(VoiceDictationGroup::refreshed_from(
            VoiceDictationSource::Dictation,
        ))
    }
}
