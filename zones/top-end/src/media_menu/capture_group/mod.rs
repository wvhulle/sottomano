mod capture_readings;
mod capturing_app;

use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element,
    widget::{Row, Space},
};
use maud::html;
use sottomano_panel_nodes::{
    group_indicators::{
        app_window_focus::AppWindowFocus,
        group_notices::ShellNotice,
        node_tree::{
            CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState,
            HeadlineValue, IndicatorNode, KeyedChildEvent, NodeAction, NodeGestures,
            NodeStateMessage, Presence, panel_node::PanelNode,
        },
    },
    group_menus::group_menu_state::GroupMenuMessage,
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::capture_indicators::CapturingAppKey,
};
use sottomano_system_readings::{
    desktop_windows_apps::window_edge_placement::WindowOwner,
    media_playback_audio::pipewire_audio::{
        ApplicationName, AppliedChange, CapturedMedium, LevelTarget, ProcessId, WindowCapture,
    },
};
use sottomano_toml_config::{Config, notification_categories::NotificationCategory};

pub use self::capture_readings::CaptureReadings;
use self::capturing_app::{CapturingApp, CapturingAppMessage, media_glyphs, medium_glyph};
use super::audio_session::AudioSession;

pub struct CaptureGroup {
    pub indicators: ChildNodes<CaptureGroup>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum CaptureMessage {
    WindowNotFound(ProcessId),
    Indicator(KeyedChildEvent<CapturingAppKey, CapturingAppMessage>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<CapturingAppKey, CapturingAppMessage>> for CaptureMessage {
    fn from(event: KeyedChildEvent<CapturingAppKey, CapturingAppMessage>) -> Self {
        CaptureMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for CaptureMessage {
    fn from(message: NodeStateMessage) -> Self {
        CaptureMessage::State(message)
    }
}

impl Index<CapturingAppKey> for CaptureGroup {
    type Output = dyn IndicatorNode<CaptureGroup>;

    fn index(&self, key: CapturingAppKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for CaptureGroup {
    type ChildKey = CapturingAppKey;
    type Child = dyn IndicatorNode<CaptureGroup>;
    type ChildMessage = CapturingAppMessage;
    type ChildInput<'parent> = CaptureReadings<'parent>;
    type Message = CaptureMessage;

    fn child_keys(&self) -> impl Iterator<Item = CapturingAppKey> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for CaptureGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Capture.title())
    }
}

impl Default for CaptureGroup {
    fn default() -> Self {
        Self {
            indicators: ChildNodes::default(),
            state: GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::Capture)),
        }
    }
}

fn application_label(process: ProcessId, window_capture: &WindowCapture) -> String {
    match &window_capture.application {
        ApplicationName::Named(name) => name.clone(),
        ApplicationName::Unnamed => format!("Process {process}"),
    }
}

fn started_notice(
    group_key: &IndicatorGroupKey,
    captured_medium: CapturedMedium,
    application: &str,
) -> ShellNotice {
    let summary_text = match captured_medium {
        CapturedMedium::Camera => "Camera in use",
        CapturedMedium::Microphone => "Microphone in use",
        CapturedMedium::Screen => "Screen shared",
    };
    ShellNotice::new(
        IndicatorGroupFamily::Capture,
        medium_glyph(captured_medium).into(),
        summary_text,
        NotificationCategory::Device,
        GroupMenuMessage::expand_group(group_key.clone()),
    )
    .with_body(html! { (application) })
}

impl CaptureGroup {
    #[must_use]
    pub fn presence(&self) -> Presence {
        if self.indicators.entries.is_empty() {
            Presence::Unlisted
        } else {
            Presence::Listed
        }
    }

    pub fn follow_captures(
        &mut self,
        applied_change: AppliedChange,
        captures_before: &BTreeMap<ProcessId, WindowCapture>,
        readings: CaptureReadings<'_>,
    ) -> NodeAction<CaptureMessage> {
        if applied_change == AppliedChange::Measured {
            return NodeAction::None;
        }
        let capturing = readings.capturing_processes();
        let notices: Vec<NodeAction<CaptureMessage>> = capturing
            .iter()
            .flat_map(|(process, window_capture)| {
                let media_before = captures_before.get(process);
                window_capture
                    .captures
                    .iter()
                    .filter(|app_capture| app_capture.medium != CapturedMedium::Microphone)
                    .filter(move |app_capture| {
                        media_before.is_none_or(|before| {
                            before
                                .captures
                                .iter()
                                .all(|earlier| earlier.medium != app_capture.medium)
                        })
                    })
                    .map(|app_capture| {
                        NodeAction::Notify(started_notice(
                            &self.state.key,
                            app_capture.medium,
                            &application_label(*process, window_capture),
                        ))
                    })
            })
            .collect();
        self.reconcile_apps(&capturing);
        NodeAction::Batch(notices)
    }

    fn reconcile_apps(&mut self, capturing: &BTreeMap<ProcessId, WindowCapture>) {
        let labels = NodeName::numbered_namesakes(
            capturing
                .iter()
                .map(|(process, window_capture)| application_label(*process, window_capture)),
        );
        let apps: Vec<CapturingAppKey> = capturing
            .keys()
            .zip(labels)
            .map(|(process, label)| CapturingAppKey {
                app_label: label.to_string(),
                process: *process,
            })
            .collect();
        self.indicators
            .entries
            .retain(|app, _entry| apps.contains(app));
        apps.into_iter().for_each(|app| {
            self.indicators
                .renew_quiet(&self.state, app.clone(), CapturingApp::from(app));
        });
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        readings: CaptureReadings<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, CaptureMessage>> {
        self.indicators
            .menu_rows(readings, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        readings: CaptureReadings<'node>,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, CaptureMessage> {
        let value = match placement {
            DrawPlacement::PanelItem if self.presence() == Presence::Unlisted => {
                return Space::new().into();
            }
            DrawPlacement::PanelItem => HeadlineValue::Shown(
                Row::with_children(
                    self.indicators
                        .entries
                        .keys()
                        .map(|app| media_glyphs(config, &readings.process_captures(app.process))),
                )
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
            ),
            DrawPlacement::GroupRow(_)
            | DrawPlacement::IndicatorRow(_)
            | DrawPlacement::Handle(_) => HeadlineValue::Absent,
        };
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::Record(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value,
                gestures: NodeGestures::default(),
            },
            readings,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(
        &self,
        readings: CaptureReadings<'_>,
        row: &NodeName,
        config: &Config,
        clock: Clock,
    ) -> CardOffer {
        match self.indicators.named_card(row, readings, config, clock) {
            CardOffer::Card(indicator_card) => CardOffer::Card(indicator_card),
            CardOffer::NoCard => {
                CardOffer::Card(NodeGestures::<CaptureMessage>::default().hover_card([]))
            }
        }
    }

    pub fn update(
        &mut self,
        message: CaptureMessage,
        audio_session: &AudioSession,
    ) -> NodeAction<CaptureMessage> {
        match message {
            CaptureMessage::WindowNotFound(process) => {
                tracing::debug!(process = %process, "capture: capturing app has no window");
                NodeAction::None
            }
            CaptureMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(CapturingAppMessage::FocusWindow) => {
                    NodeAction::Shell(ShellRequest::FocusAppWindow(AppWindowFocus {
                        owner: WindowOwner::Process(key.process),
                        unmatched: CaptureMessage::WindowNotFound(key.process),
                    }))
                }
                ChildEvent::Node(CapturingAppMessage::ToggleRecordingMute) => {
                    audio_session.toggle_mute(LevelTarget::AppRecording(key.process));
                    NodeAction::None
                }
                ChildEvent::State(message) => {
                    self.indicators
                        .child_state_changed(key, message, &self.state)
                }
            },
            CaptureMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }
}
