use std::{borrow::Cow, time::Duration};

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{Alignment, Element, widget::Row};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
    NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_durations::duration_text,
    shell_theme::{menu_row_metrics::menu_metrics, status_look::StatusLook},
};
use sottomano_system_readings::media_playback_audio::pipewire_audio::{
    AppCapture, AudioGraph, CapturedMedium, DeviceDescription, ProcessId, WindowCapture,
};
use sottomano_toml_config::{Config, severity::Severity};

pub struct CapturingApp {
    pub process: ProcessId,
    pub name: NodeName,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum CapturingAppMessage {
    FocusWindow,
    WindowNotFound,
    ToggleRecordingMute,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CapturingAppMessage {
    fn from(message: NodeStateMessage) -> Self {
        CapturingAppMessage::State(message)
    }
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

impl CapturingApp {
    fn window_capture(&self, audio: &LatestSourceValue<AudioGraph>) -> WindowCapture {
        audio
            .get()
            .map(|graph| graph.process_captures(self.process))
            .unwrap_or_default()
    }
}

impl PanelNode for CapturingApp {
    type Message = CapturingAppMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<AudioGraph>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        audio: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, CapturingAppMessage> {
        let window_capture = self.window_capture(audio);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, audio)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name.to_string())
                        .icon(move |_engagement| media_glyphs(config, &window_capture))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(media_glyphs(config, &window_capture))
                .pressed_by(self.gestures(config, audio))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => media_glyphs(config, &window_capture),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        audio: Self::FromParent<'node>,
    ) -> NodeGestures<'node, CapturingAppMessage> {
        let focus = NodeGesture {
            gesture: MouseGesture::LeftClick,
            does: Cow::Borrowed("focus its window"),
            response: GestureResponse::Sends(CapturingAppMessage::FocusWindow),
        };
        let mute = self
            .window_capture(audio)
            .captures
            .iter()
            .any(|app_capture| app_capture.medium == CapturedMedium::Microphone)
            .then(|| NodeGesture {
                gesture: MouseGesture::RightClick,
                does: Cow::Borrowed("mute or unmute its recording"),
                response: GestureResponse::Sends(CapturingAppMessage::ToggleRecordingMute),
            });
        NodeGestures {
            gestures: [focus].into_iter().chain(mute).collect(),
        }
    }

    fn update(
        &mut self,
        message: CapturingAppMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<CapturingAppMessage> {
        match message {
            CapturingAppMessage::State(message) => self.state.update(message, parent_state),
            CapturingAppMessage::FocusWindow
            | CapturingAppMessage::WindowNotFound
            | CapturingAppMessage::ToggleRecordingMute => NodeAction::None,
        }
    }
}

impl CardedNode for CapturingApp {
    fn name(&self) -> NodeName {
        self.name.clone()
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        audio: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, audio)
            .hover_card([audio.section(|graph| {
                SectionBody::from(dictionary_table(
                    graph
                        .process_captures(self.process)
                        .captures
                        .iter()
                        .map(|app_capture| capture_cell(app_capture, clock, config)),
                ))
            })])
    }
}
