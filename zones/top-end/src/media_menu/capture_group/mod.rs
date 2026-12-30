use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    GroupNode, KeyedGroupMessage, ListedIndicator, group_state_changed, indicator_state_changed,
    replace_indicators,
};
use sottomano_surfaces::{
    glyph_icons::icon_glyph::IconGlyph, menu_handles::menu_group_keys::MediaGroupKey,
};

use crate::media_menu::{MediaInput, MediaMenu, menu_routing::MediaMenuMessage};
mod capture_readings;
mod capturing_app;

use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::{Alignment, widget::Row};
use maud::html;
use sottomano_panel_nodes::{
    group_indicators::{
        app_window_focus::AppWindowFocus,
        group_notices::ShellNotice,
        node_tree::{
            CardOffer, ChildEvent, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
            IndicatorNode, KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage, Presence,
            panel_node::PanelNode,
        },
    },
    group_menus::group_menu_state::GroupMenuMessage,
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_key::{IndicatorGroupFamily, NodeName},
    indicator_keys::capture_indicators::CapturingAppKey,
};
use sottomano_system_readings::{
    desktop_windows_apps::window_edge_placement::WindowOwner,
    media_playback_audio::pipewire_audio::{
        ApplicationName, CapturedMedium, LevelTarget, ProcessId, WindowCapture,
    },
};
use sottomano_toml_config::{Config, notification_categories::NotificationCategory};

pub use self::capture_readings::CaptureReadings;
use self::capturing_app::{CapturingApp, CapturingAppMessage, media_glyphs, medium_glyph};

#[derive(Default)]
pub struct CaptureGroup {
    pub seen_captures: BTreeMap<ProcessId, WindowCapture>,
    pub indicators: BTreeMap<CapturingAppKey, Box<dyn IndicatorNode<CaptureGroup>>>,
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for CaptureGroup {
    type ChildKey = CapturingAppKey;
    type Child = dyn IndicatorNode<CaptureGroup>;
    type ChildMessage = CapturingAppMessage;
    type ChildInput<'parent> = CaptureReadings<'parent>;
    type Message = CaptureMessage;

    fn child_keys(&self) -> impl Iterator<Item = CapturingAppKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for CaptureGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Capture.title())
    }
}

fn application_label(process: ProcessId, window_capture: &WindowCapture) -> String {
    match &window_capture.application {
        ApplicationName::Named(name) => name.clone(),
        ApplicationName::Unnamed => format!("Process {process}"),
    }
}

fn started_notice(
    group_key: &MediaGroupKey,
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
        GroupMenuMessage::expand_group(group_key.clone().into()),
    )
    .with_body(html! { (application) })
}

impl CaptureGroup {
    fn reconcile_apps(
        &mut self,
        group_key: &MediaGroupKey,
        capturing: &BTreeMap<ProcessId, WindowCapture>,
    ) {
        let labels = NodeName::numbered_namesakes(
            capturing
                .iter()
                .map(|(process, window_capture)| application_label(*process, window_capture)),
        );
        let fresh_apps = capturing
            .keys()
            .zip(labels)
            .map(|(process, label)| {
                let app_label = label.to_string();
                (
                    CapturingAppKey {
                        app_label: app_label.clone(),
                    },
                    CapturingApp::new(app_label, *process),
                )
            })
            .collect();
        replace_indicators(&mut self.indicators, fresh_apps, group_key, &self.state);
    }
}

impl GroupNode for CaptureGroup {
    type Parent = MediaMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![
            ListedIndicator::discovered(
                CapturingApp::discovered_glyph(),
                "Each recording app",
                CapturingApp::listed_sections(),
            )
            .pressed(&CapturingApp::listed_presses()),
        ]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn presence(&self, _input: MediaInput<'_>) -> Presence {
        if self.indicators.is_empty() {
            Presence::Unlisted
        } else {
            Presence::Listed
        }
    }

    fn child_input<'node>(&'node self, input: MediaInput<'node>) -> CaptureReadings<'node> {
        CaptureReadings {
            graph: &input.audio_session.graph,
            camera_holders: input.camera_holders,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Record(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        input: MediaInput<'node>,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        let readings = self.child_input(input);
        let value = match placement {
            DrawPlacement::PanelItem => HeadlineValue::Shown(
                Row::with_children(
                    self.seen_captures
                        .keys()
                        .map(|process| media_glyphs(config, &readings.process_captures(*process))),
                )
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
            ),
            DrawPlacement::GroupRow(_)
            | DrawPlacement::IndicatorRow(_)
            | DrawPlacement::Handle(_) => HeadlineValue::Absent,
        };
        GroupHeadline {
            title: self.to_string(),
            icon: self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
            value,
            gestures: NodeGestures::default(),
        }
    }
    fn headline_card<'node>(
        &'node self,
        _input: MediaInput<'node>,
        _config: &'node Config,
        _clock: Clock,
    ) -> CardOffer {
        CardOffer::Card(NodeGestures::<CaptureMessage>::default().hover_card([]))
    }

    fn parent_reading_changed(
        &mut self,
        group_key: &MediaGroupKey,
        input: MediaInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<CaptureMessage> {
        let readings = self.child_input(input);
        let capturing = readings.capturing_processes();
        let notices: Vec<NodeAction<CaptureMessage>> = capturing
            .iter()
            .flat_map(|(process, window_capture)| {
                let media_before = self.seen_captures.get(process);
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
                            group_key,
                            app_capture.medium,
                            &application_label(*process, window_capture),
                        ))
                    })
            })
            .collect();
        self.reconcile_apps(group_key, &capturing);
        self.seen_captures = capturing;
        NodeAction::Batch(notices)
    }

    fn update(
        &mut self,
        group_key: &MediaGroupKey,
        message: CaptureMessage,
        input: MediaInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<CaptureMessage> {
        let audio_session = input.audio_session;
        match message {
            CaptureMessage::WindowNotFound(process) => {
                tracing::debug!(process = %process, "capture: capturing app has no window");
                NodeAction::None
            }
            CaptureMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(CapturingAppMessage::FocusWindow(process)) => {
                    NodeAction::Shell(ShellRequest::FocusAppWindow(AppWindowFocus {
                        owner: WindowOwner::Process(process),
                        unmatched: CaptureMessage::WindowNotFound(process),
                    }))
                }
                ChildEvent::Node(CapturingAppMessage::ToggleRecordingMute(process)) => {
                    audio_session.toggle_mute(LevelTarget::AppRecording(process));
                    NodeAction::None
                }
                ChildEvent::State(message) => indicator_state_changed(
                    &mut self.indicators,
                    key,
                    message,
                    group_key,
                    &self.state,
                ),
            },
            CaptureMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: MediaInput<'_>,
        _config: &Config,
    ) -> Subscription<CaptureMessage> {
        Subscription::none()
    }
}

impl From<KeyedGroupMessage<MediaGroupKey, CaptureMessage>> for MediaMenuMessage {
    fn from(keyed: KeyedGroupMessage<MediaGroupKey, CaptureMessage>) -> Self {
        MediaMenuMessage::Capture(keyed.message)
    }
}

impl TryFrom<MediaMenuMessage> for CaptureMessage {
    type Error = MediaMenuMessage;

    fn try_from(message: MediaMenuMessage) -> Result<Self, MediaMenuMessage> {
        match message {
            MediaMenuMessage::Capture(message) => Ok(message),
            other => Err(other),
        }
    }
}
