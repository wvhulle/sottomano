use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
    time::Duration,
};

use corredo::press_actions::{MouseGesture, PressAction};
use iced::{Alignment, Element, widget::Row};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, GestureResponse, IndicatorNode, NodeGestures, PressStates, SectionNode,
    panel_node::PanelNode,
    press_states::{PressNode, PressOffer},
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
    localized_text::localized_durations::duration_text,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    Source,
    media_playback_audio::pipewire_audio::{
        AppCapture, AudioGraphSource, CapturedMedium, DeviceDescription, ProcessId, WindowCapture,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{CaptureGroup, CaptureReadings};

#[derive(Debug, Clone, Copy)]
pub enum CapturingAppMessage {
    FocusWindow(ProcessId),
    ToggleRecordingMute(ProcessId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MicrophoneCapture {
    Recording,
    NotRecording,
}

pub(super) fn medium_glyph(captured_medium: CapturedMedium) -> Phosphor {
    match captured_medium {
        CapturedMedium::Camera => Phosphor::VideoCamera(Weight::Regular),
        CapturedMedium::Microphone => Phosphor::Microphone(Weight::Regular),
        CapturedMedium::Screen => Phosphor::Monitor(Weight::Regular),
    }
}

fn medium_label(captured_medium: CapturedMedium) -> &'static str {
    match captured_medium {
        CapturedMedium::Camera => "Camera",
        CapturedMedium::Microphone => "Microphone",
        CapturedMedium::Screen => "Screen",
    }
}

pub(super) fn media_glyphs<'node, Message: 'node>(
    config: &Config,
    window_capture: &WindowCapture,
) -> Element<'node, Message> {
    let warning_look = StatusLook {
        severity: Severity::Warning,
        ..StatusLook::default()
    };
    Row::with_children(window_capture.captures.iter().map(|app_capture| {
        IconGlyph::from(medium_glyph(app_capture.medium))
            .view(config.theme.font.icon_size_px, warning_look.glyph_color())
    }))
    .spacing(config.theme.spacing.item_gap)
    .align_y(Alignment::Center)
    .into()
}

fn capture_cell(app_capture: &AppCapture, clock: Clock, config: &Config) -> LabeledValue {
    let source = match &app_capture.source {
        DeviceDescription::Described(description) => description.clone(),
        DeviceDescription::Undescribed => medium_label(app_capture.medium).to_lowercase(),
    };
    let elapsed = clock
        .wall
        .duration_since(app_capture.since)
        .inspect_err(|error| tracing::debug!(error = %error, "capture: start lies in the future"))
        .ok();
    let shown = match elapsed {
        Some(elapsed) => format!(
            "{source}, for {}",
            duration_text(elapsed.max(Duration::from_secs(1)), config.calendar.locale)
        ),
        None => source,
    };
    LabeledValue::new(medium_label(app_capture.medium), shown)
}

pub struct CapturingApp {
    pub state: ChildState,
    pub app_label: String,
    pub process: ProcessId,
    pub sections: BTreeMap<CapturingAppSection, SectionNode<CapturingApp>>,
    pub press_states: PressStates<CapturingApp, MicrophoneCapture>,
}

impl CapturingApp {
    pub(crate) fn listed_sections() -> BTreeMap<CapturingAppSection, SectionNode<CapturingApp>> {
        BTreeMap::from([(
            CapturingAppSection::Captures,
            SectionNode::<CapturingApp>::listed(
                AudioGraphSource::NAME,
                |node, readings, config, clock| {
                    readings.graph.section(|_graph| {
                        SectionBody::from(dictionary_table(
                            readings
                                .process_captures(node.process)
                                .captures
                                .iter()
                                .map(|app_capture| capture_cell(app_capture, clock, config)),
                        ))
                    })
                },
            ),
        )])
    }

    pub(crate) fn listed_presses() -> PressStates<CapturingApp, MicrophoneCapture> {
        PressStates {
            current: |node, readings| {
                let records_microphone = readings
                    .process_captures(node.process)
                    .captures
                    .iter()
                    .any(|app_capture| app_capture.medium == CapturedMedium::Microphone);
                PressOffer::Offered(if records_microphone {
                    MicrophoneCapture::Recording
                } else {
                    MicrophoneCapture::NotRecording
                })
            },
            presses: BTreeMap::from([
                (
                    MicrophoneCapture::Recording,
                    vec![
                        focus_press(),
                        PressNode {
                            gesture: MouseGesture::RightClick,
                            does: "mute or unmute its recording",
                            respond: |node: &CapturingApp, _microphone, _readings, _config| {
                                GestureResponse::Sends(CapturingAppMessage::ToggleRecordingMute(
                                    node.process,
                                ))
                            },
                        },
                    ],
                ),
                (MicrophoneCapture::NotRecording, vec![focus_press()]),
            ]),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CapturingAppSection {
    Captures,
}

fn focus_press() -> PressNode<CapturingApp, MicrophoneCapture> {
    PressNode {
        gesture: MouseGesture::LeftClick,
        does: "focus its window",
        respond: |node: &CapturingApp, _microphone, _readings, _config| {
            GestureResponse::Sends(CapturingAppMessage::FocusWindow(node.process))
        },
    }
}

impl CapturingApp {
    pub fn new(app_label: String, process: ProcessId) -> Self {
        Self {
            state: ChildState::default(),
            app_label,
            process,
            sections: Self::listed_sections(),
            press_states: Self::listed_presses(),
        }
    }
}

impl Display for CapturingApp {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.app_label)
    }
}

impl Index<CapturingAppSection> for CapturingApp {
    type Output = SectionNode<CapturingApp>;

    fn index(&self, section: CapturingAppSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for CapturingApp {
    type ChildKey = CapturingAppSection;
    type Child = SectionNode<CapturingApp>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = CaptureReadings<'parent>;
    type Message = CapturingAppMessage;

    fn child_keys(&self) -> impl Iterator<Item = CapturingAppSection> {
        self.sections.keys().copied()
    }
}

impl CapturingApp {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::Record(Weight::Regular).into()
    }
}

impl IndicatorNode<CaptureGroup> for CapturingApp {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn icon<'node>(
        &'node self,
        input: CaptureReadings<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, CapturingAppMessage> {
        media_glyphs(config, &input.process_captures(self.process))
    }

    fn gestures<'node>(
        &'node self,
        input: CaptureReadings<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, CapturingAppMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
