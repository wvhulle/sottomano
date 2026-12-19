mod capturing_app;

use std::{collections::BTreeMap, mem::take};

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{Alignment, Element, Subscription, widget::Row};
use maud::html;
use sottomano_panel_nodes::{
    group_indicators::{
        app_window_focus::AppWindowFocus,
        group_notices::ShellNotice,
        node_tree::{
            CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeGestures,
            NodeStateMessage, PanelItem, PanelNode, PinState, Presence, RestoredStates,
        },
        row_selection::RowSelection,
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
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    desktop_windows_apps::window_edge_placement::WindowOwner,
    media_playback_audio::pipewire_audio::{
        ApplicationName, AppliedChange, AudioGraph, CapturedMedium, LevelTarget, ProcessId,
        WindowCapture,
    },
};
use sottomano_toml_config::{Config, notification_categories::NotificationCategory};

pub use self::capturing_app::{CapturingApp, CapturingAppMessage};
use self::capturing_app::{media_glyphs, medium_glyph};
use super::audio_session::AudioSession;

pub struct CaptureGroup {
    pub apps: Vec<CapturingApp>,
    pub stored: RestoredStates,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum CaptureMessage {
    App(ProcessId, CapturingAppMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CaptureMessage {
    fn from(message: NodeStateMessage) -> Self {
        CaptureMessage::State(message)
    }
}

impl Default for CaptureGroup {
    fn default() -> Self {
        Self {
            apps: Vec::new(),
            stored: RestoredStates::Unrestored,
            state: GroupState::from(IndicatorGroupIdentity::sole(IndicatorGroupFamily::Capture)),
        }
    }
}

fn application_label(process: ProcessId, window_capture: &WindowCapture) -> String {
    match &window_capture.application {
        ApplicationName::Named(name) => name.clone(),
        ApplicationName::Unnamed => format!("Process {}", process.0),
    }
}

fn app_message(
    process: ProcessId,
) -> impl Fn(CapturingAppMessage) -> CaptureMessage + Clone + Send + 'static {
    move |message| CaptureMessage::App(process, message)
}

fn started_notice(
    identity: &IndicatorGroupIdentity,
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
        GroupMenuMessage::expand_group(identity.clone()),
    )
    .with_body(html! { (application) })
}

fn capture_icon<'node>(config: &Config) -> Element<'node, CaptureMessage> {
    IconGlyph::from(Phosphor::Record(Weight::Regular))
        .view(config.theme.font.icon_size_px, text_color)
}

impl CaptureGroup {
    #[must_use]
    pub fn presence(&self) -> Presence {
        if self.apps.is_empty() {
            Presence::Unlisted
        } else {
            Presence::Listed
        }
    }

    pub fn follow_graph(
        &mut self,
        applied_change: AppliedChange,
        captures_before: &BTreeMap<ProcessId, WindowCapture>,
        audio: &LatestSourceValue<AudioGraph>,
    ) -> NodeAction<CaptureMessage> {
        if applied_change == AppliedChange::Measured {
            return NodeAction::None;
        }
        let capturing = audio
            .get()
            .map(AudioGraph::capturing_processes)
            .unwrap_or_default();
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
                            &self.state.identity,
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
        let names = NodeName::numbered_namesakes(
            capturing
                .iter()
                .map(|(process, window_capture)| application_label(*process, window_capture)),
        );
        let mut previous_apps = take(&mut self.apps);
        self.apps = capturing
            .keys()
            .zip(names)
            .map(|(process, name)| {
                let kept = previous_apps
                    .iter()
                    .position(|app| app.process == *process && app.name == name);
                if let Some(position) = kept {
                    return previous_apps.swap_remove(position);
                }
                let mut state = IndicatorState::from(self.state.row_key(&name));
                self.stored.prepare(&mut state);
                CapturingApp {
                    process: *process,
                    name,
                    state,
                }
            })
            .collect();
    }

    fn placed_apps<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        selection: RowSelection,
        audio: &'node LatestSourceValue<AudioGraph>,
        placed: impl Fn(&IndicatorState, Element<'node, CaptureMessage>) -> Placed,
    ) -> Vec<Placed> {
        self.apps
            .iter()
            .filter(|app| selection.admits(app.state.effective_pin(&self.state)))
            .map(|app| {
                placed(
                    &app.state,
                    app.view(config, clock, place, audio, &self.state)
                        .map(app_message(app.process)),
                )
            })
            .collect()
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        audio: &'node LatestSourceValue<AudioGraph>,
    ) -> Vec<MenuItem<'node, CaptureMessage>> {
        self.placed_apps(
            config,
            clock,
            DrawPlacement::MenuRow(layout),
            RowSelection::Listed,
            audio,
            |app_state: &IndicatorState, element| app_state.menu_item(element, &self.state),
        )
    }

    fn forward_to_apps(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<CaptureMessage> {
        NodeAction::Batch(
            self.apps
                .iter_mut()
                .map(|app| {
                    app.update(
                        CapturingAppMessage::State(message.clone()),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(app_message(app.process))
                })
                .collect(),
        )
    }

    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Capture.title())
    }

    #[must_use]
    pub fn card(
        &self,
        config: &Config,
        clock: Clock,
        row: &NodeName,
        audio: &LatestSourceValue<AudioGraph>,
    ) -> Option<HoverCard> {
        match self.apps.iter().find(|app| app.name == *row) {
            Some(app) => Some(app.hover_card(config, clock, audio, &self.state)),
            None => Some(NodeGestures::<CaptureMessage>::default().hover_card(Vec::new())),
        }
    }
}

impl PanelNode for CaptureGroup {
    type Message = CaptureMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<AudioGraph>;
    type ParentState<'parent> = &'parent AudioSession;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        audio: Self::FromParent<'node>,
        _audio_session: Self::ParentState<'node>,
    ) -> Element<'node, CaptureMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| capture_icon(config))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let pinned_headline = (self.state.pin == PinState::Pinned
                    && self.presence() == Presence::Listed)
                    .then(|| {
                        PanelItem::new(capture_icon(config))
                            .value(
                                Row::with_children(audio.get().into_iter().flat_map(|graph| {
                                    self.apps.iter().map(|app| {
                                        media_glyphs(config, &graph.process_captures(app.process))
                                    })
                                }))
                                .spacing(config.theme.spacing.item_gap)
                                .align_y(Alignment::Center)
                                .into(),
                            )
                            .group_view(&self.state, config)
                    });
                Row::with_children(pinned_headline.into_iter().chain(self.placed_apps(
                    config,
                    clock,
                    placement,
                    RowSelection::Pinned,
                    audio,
                    |_app_state, element| element,
                )))
                .align_y(Alignment::Center)
                .into()
            }
            DrawPlacement::Handle(_) => capture_icon(config),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _audio: Self::FromParent<'node>,
    ) -> NodeGestures<'node, CaptureMessage> {
        NodeGestures::default()
    }

    fn update(
        &mut self,
        message: CaptureMessage,
        config: &Config,
        clock: Clock,
        audio_session: Self::ParentState<'_>,
    ) -> NodeAction<CaptureMessage> {
        match message {
            CaptureMessage::App(process, CapturingAppMessage::FocusWindow) => {
                NodeAction::Shell(ShellRequest::FocusAppWindow(AppWindowFocus {
                    owner: WindowOwner::Process(process.0.unsigned_abs()),
                    unmatched: CaptureMessage::App(process, CapturingAppMessage::WindowNotFound),
                }))
            }
            CaptureMessage::App(process, CapturingAppMessage::WindowNotFound) => {
                tracing::debug!(process = process.0, "capture: capturing app has no window");
                NodeAction::None
            }
            CaptureMessage::App(process, CapturingAppMessage::ToggleRecordingMute) => {
                audio_session.toggle_mute(LevelTarget::AppRecording(process));
                NodeAction::None
            }
            CaptureMessage::App(process, message) => {
                let Some(app) = self.apps.iter_mut().find(|app| app.process == process) else {
                    return NodeAction::None;
                };
                app.update(message, config, clock, &self.state)
                    .map(app_message(process))
            }
            CaptureMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.stored.update(&message);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_apps(&message, config, clock),
                ])
            }
            CaptureMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_apps(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        _audio_session: Self::ParentState<'_>,
    ) -> Subscription<CaptureMessage> {
        Subscription::none()
    }
}
