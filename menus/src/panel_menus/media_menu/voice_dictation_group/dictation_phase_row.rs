use iced::{Element, Subscription};
use notulist_client::{DictationError, DictationPhase, MicrophoneOpenError, MicrophoneSilence};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    SnapshotSource, voice_dictation_input::notulist_dbus_dictation::NotulistDictation,
};
use sottomano_toml_config::severity::Severity;

use super::{
    DICTATION_GLYPH, VoiceDictationGroup, VoiceDictationInteraction, VoiceDictationSource,
    speech_model_row::model_load_error_rows,
};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
        toggle_control::SwitchPosition,
    },
    panel_menus::{
        media_menu::voice_dictation_group::VoiceDictationGroupNode, menu_routing::PanelMenusMessage,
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

pub fn notulist_dictation_indicator(dictation: &NotulistDictation) -> GroupIndicator<'_> {
    let glyph: IconGlyph = match dictation.phase {
        DictationPhase::LoadingModel => Phosphor::HourglassMedium(Weight::Regular),
        DictationPhase::Idle => Phosphor::Microphone(Weight::Regular),
        DictationPhase::Listening => Phosphor::Record(Weight::Regular),
        DictationPhase::Finishing => Phosphor::CursorText(Weight::Regular),
        DictationPhase::StoppedByError(_) => Phosphor::MicrophoneSlash(Weight::Regular),
    }
    .into();
    let state = match dictation.phase {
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
    };
    GroupIndicator::glyph_only(NotulistDictation::NAME, glyph)
        .with_status_look(state)
        .with_hover_card(Box::new(move |_| notulist_dictation_hover_card(dictation)))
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

impl VoiceDictationGroup {
    pub(super) fn dictation_headline(&self) -> GroupIndicator<'_> {
        self.wired_dictation_row(
            self.dictation
                .indicator(notulist_dictation_indicator, DICTATION_GLYPH.into()),
        )
        .with_headline_glyph(Phosphor::ChatTeardropText(Weight::Regular).into())
    }

    pub(super) fn dictation_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.dictation
            .indicator_rows(
                |held_snapshot| vec![notulist_dictation_indicator(held_snapshot)],
                DICTATION_GLYPH.into(),
            )
            .into_iter()
            .map(|dictation_row| self.wired_dictation_row(dictation_row))
            .collect()
    }

    fn wired_dictation_row<'view>(
        &'view self,
        dictation_row: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        match self.dictation.get() {
            Some(held_snapshot) => self.dictation_indicator(
                dictation_row,
                SwitchPosition::from(held_snapshot),
                press_does(held_snapshot),
            ),
            None => self.dictation_indicator(
                dictation_row,
                SwitchPosition::Off,
                "start dictating at the cursor",
            ),
        }
    }

    fn dictation_indicator<'view>(
        &'view self,
        dictation_row: GroupIndicator<'view>,
        switch_position: SwitchPosition,
        press_text: &'static str,
    ) -> GroupIndicator<'view> {
        dictation_row
            .on_switch_press(
                switch_position,
                press_text,
                VoiceDictationInteraction::ToggleRecording,
            )
            .with_hover_card(Box::new(move |_| {
                self.dictation
                    .sections_described_by(notulist_dictation_hover_card)
            }))
            .refreshed_by(Self::refreshed_from(VoiceDictationSource::Dictation))
    }
}

pub struct DictationPhaseRow<'model> {
    pub group: VoiceDictationGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for DictationPhaseRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
