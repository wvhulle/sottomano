use sottomano_panel_nodes::group_indicators::node_tree::CardedNode;
use sottomano_surfaces::hover_cards::hover_card_body::shown_hover_card::{AlertWatch, HoverCard};
use sottomano_system_readings::ShellSource;
mod context_switches;
mod daily_totals;
mod focus_alerts;
mod focus_session;
mod focus_timeline;
mod focus_tracker;
mod focus_tracking;
mod sqlite_focus_spans;

use chrono::{DateTime, Utc};
use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{Alignment, Element, Subscription, Task, widget::row};
use sottomano_panel_nodes::group_indicators::node_tree::{
    DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, PanelItem, PanelNode,
    PinState, ToastingState, WatchSetting,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
pub use sottomano_system_readings::login_session_presence::focus_time_ledger::FocusSignal;
use sottomano_system_readings::login_session_presence::session_power_actions::SessionAction;
use sottomano_toml_config::{Config, panel_menus::agenda_menu::focus_session::FocusSessionConfig};

pub use self::focus_tracker::TrackerMessage;
use self::{
    context_switches::{CONTEXT_SWITCHES_NAME, ContextSwitches},
    daily_totals::{DAILY_BUDGET_NAME, DailyTotals, DailyTotalsGauge},
    focus_session::{FOCUS_SESSION_NAME, FocusSessionRun},
    focus_timeline::FocusTimelineChart,
    focus_tracker::FocusTracker,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarningSnooze {
    NotSnoozed,
    SnoozedUntil(DateTime<Utc>),
}

impl ShellSource for SessionFocusState {}

pub struct SessionFocusState {
    pub tracker: FocusTracker,
    pub snooze: WarningSnooze,
    pub daily_totals: DailyTotalsGauge,
}

#[derive(Debug, Clone)]
pub enum FocusAlertMessage {
    BreakStarted(SessionAction),
    WarningSnoozed,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for FocusAlertMessage {
    fn from(message: NodeStateMessage) -> Self {
        FocusAlertMessage::State(message)
    }
}

pub struct SessionFocusGroup {
    pub focus_state: SessionFocusState,
    pub focus_session_run: FocusSessionRun,
    pub focus_timeline: FocusTimelineChart,
    pub daily_totals: DailyTotals,
    pub context_switches: ContextSwitches,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum SessionFocusMessage {
    Tracker(TrackerMessage),
    FocusSessionRun(FocusAlertMessage),
    FocusTimeline(FocusAlertMessage),
    DailyTotals(NodeStateMessage),
    ContextSwitches(NodeStateMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for SessionFocusMessage {
    fn from(message: NodeStateMessage) -> Self {
        SessionFocusMessage::State(message)
    }
}

impl SessionFocusGroup {
    fn icon_view<'node>(config: &Config) -> Element<'node, SessionFocusMessage> {
        IconGlyph::from(Phosphor::UserFocus(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    #[must_use]
    pub fn started_at(config: &FocusSessionConfig, clock: Clock) -> Self {
        let tracker = FocusTracker::started_at(clock.utc());
        let daily_totals = DailyTotalsGauge::new(&tracker.ledger.accounted(config), clock.utc());
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::SessionFocus,
        ));
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        let toasting_state = |name| ToastingState {
            indicator: row_state(name),
            watch: WatchSetting::Unset,
            default_watch: AlertWatch::Unwatched,
        };
        Self {
            focus_state: SessionFocusState {
                tracker,
                snooze: WarningSnooze::NotSnoozed,
                daily_totals,
            },
            focus_session_run: FocusSessionRun {
                state: toasting_state(FOCUS_SESSION_NAME),
            },
            focus_timeline: FocusTimelineChart {
                state: toasting_state(focus_timeline::FOCUS_TIMELINE_NAME),
            },
            daily_totals: DailyTotals {
                state: toasting_state(DAILY_BUDGET_NAME),
            },
            context_switches: ContextSwitches {
                state: row_state(CONTEXT_SWITCHES_NAME),
            },
            state,
        }
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, SessionFocusMessage>> {
        let input = &self.focus_state;
        vec![
            self.focus_timeline.state.indicator.menu_item(
                self.focus_timeline
                    .view(
                        config,
                        clock,
                        DrawPlacement::MenuRow(layout),
                        input,
                        &self.state,
                    )
                    .map(SessionFocusMessage::FocusTimeline),
                &self.state,
            ),
            self.daily_totals.state.indicator.menu_item(
                self.daily_totals
                    .view(
                        config,
                        clock,
                        DrawPlacement::MenuRow(layout),
                        input,
                        &self.state,
                    )
                    .map(SessionFocusMessage::DailyTotals),
                &self.state,
            ),
            self.context_switches.state.menu_item(
                self.context_switches
                    .view(
                        config,
                        clock,
                        DrawPlacement::MenuRow(layout),
                        input,
                        &self.state,
                    )
                    .map(SessionFocusMessage::ContextSwitches),
                &self.state,
            ),
        ]
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SessionFocusMessage> {
        NodeAction::Batch(vec![
            self.focus_session_run
                .update(
                    FocusAlertMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(SessionFocusMessage::FocusSessionRun),
            self.focus_timeline
                .update(
                    FocusAlertMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(SessionFocusMessage::FocusTimeline),
            self.daily_totals
                .update(message.clone(), config, clock, &self.state)
                .map(SessionFocusMessage::DailyTotals),
            self.context_switches
                .update(message.clone(), config, clock, &self.state)
                .map(SessionFocusMessage::ContextSwitches),
        ])
    }
}

impl PanelNode for SessionFocusGroup {
    type Message = SessionFocusMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, SessionFocusMessage> {
        let focus_state = &self.focus_state;
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| SessionFocusGroup::icon_view(config))
                    .value(FocusSessionRun::value_view(config, focus_state, clock))
                    .toggles(self.state.toggles(
                        config,
                        [
                            &self.focus_session_run.state,
                            &self.focus_timeline.state,
                            &self.daily_totals.state,
                        ],
                    )),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::Handle(_) => row![
                SessionFocusGroup::icon_view(config),
                FocusSessionRun::value_view(config, focus_state, clock)
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::PanelItem => row((self.state.pin == PinState::Pinned)
                .then(|| {
                    PanelItem::new(SessionFocusGroup::icon_view(config))
                        .value(FocusSessionRun::value_view(config, focus_state, clock))
                        .group_view(&self.state, config)
                })
                .into_iter()
                .chain(
                    [
                        (self
                            .focus_session_run
                            .state
                            .indicator
                            .effective_pin(&self.state)
                            == PinState::Pinned)
                            .then(|| {
                                self.focus_session_run
                                    .view(
                                        config,
                                        clock,
                                        DrawPlacement::PanelItem,
                                        &self.focus_state,
                                        &self.state,
                                    )
                                    .map(SessionFocusMessage::FocusSessionRun)
                            }),
                        (self
                            .focus_timeline
                            .state
                            .indicator
                            .effective_pin(&self.state)
                            == PinState::Pinned)
                            .then(|| {
                                self.focus_timeline
                                    .view(
                                        config,
                                        clock,
                                        DrawPlacement::PanelItem,
                                        &self.focus_state,
                                        &self.state,
                                    )
                                    .map(SessionFocusMessage::FocusTimeline)
                            }),
                        (self.daily_totals.state.indicator.effective_pin(&self.state)
                            == PinState::Pinned)
                            .then(|| {
                                self.daily_totals
                                    .view(
                                        config,
                                        clock,
                                        DrawPlacement::PanelItem,
                                        &self.focus_state,
                                        &self.state,
                                    )
                                    .map(SessionFocusMessage::DailyTotals)
                            }),
                        (self.context_switches.state.effective_pin(&self.state)
                            == PinState::Pinned)
                            .then(|| {
                                self.context_switches
                                    .view(
                                        config,
                                        clock,
                                        DrawPlacement::PanelItem,
                                        &self.focus_state,
                                        &self.state,
                                    )
                                    .map(SessionFocusMessage::ContextSwitches)
                            }),
                    ]
                    .into_iter()
                    .flatten(),
                ))
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn update(
        &mut self,
        message: SessionFocusMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<SessionFocusMessage> {
        let focus_config = &config.panel_menus.agenda.focus_session;
        match message {
            SessionFocusMessage::Tracker(message) => {
                let span_writes =
                    self.focus_state
                        .tracker
                        .update(message, focus_config, clock.utc());
                self.focus_state.daily_totals = DailyTotalsGauge::new(
                    &self.focus_state.tracker.ledger.accounted(focus_config),
                    clock.utc(),
                );
                NodeAction::Batch(vec![
                    Task::future(span_writes).discard().into(),
                    self.raised_alerts(config, clock),
                ])
            }
            SessionFocusMessage::FocusSessionRun(FocusAlertMessage::State(message)) => self
                .focus_session_run
                .update(
                    FocusAlertMessage::State(message),
                    config,
                    clock,
                    &self.state,
                )
                .map(SessionFocusMessage::FocusSessionRun),
            SessionFocusMessage::FocusTimeline(FocusAlertMessage::State(message)) => self
                .focus_timeline
                .update(
                    FocusAlertMessage::State(message),
                    config,
                    clock,
                    &self.state,
                )
                .map(SessionFocusMessage::FocusTimeline),
            SessionFocusMessage::FocusSessionRun(pressed)
            | SessionFocusMessage::FocusTimeline(pressed) => {
                self.alert_pressed(&pressed, config, clock)
            }
            SessionFocusMessage::DailyTotals(message) => self
                .daily_totals
                .update(message, config, clock, &self.state)
                .map(SessionFocusMessage::DailyTotals),
            SessionFocusMessage::ContextSwitches(message) => self
                .context_switches
                .update(message, config, clock, &self.state)
                .map(SessionFocusMessage::ContextSwitches),
            SessionFocusMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            SessionFocusMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<SessionFocusMessage> {
        Subscription::run_with(
            config.panel_menus.agenda.focus_session.idle_detection_delay,
            FocusTracker::idle_messages,
        )
        .map(SessionFocusMessage::Tracker)
    }
}

impl SessionFocusGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::SessionFocus.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        let headline_name = self.focus_session_run.name();
        let row = self.state.headline_row(row, &headline_name);
        match row {
            name if *name == self.focus_session_run.name() => Some(
                self.focus_session_run
                    .hover_card(config, clock, &self.focus_state, &self.state),
            ),
            name if *name == self.focus_timeline.name() => {
                Some(
                    self.focus_timeline
                        .hover_card(config, clock, &self.focus_state, &self.state),
                )
            }
            name if *name == self.daily_totals.name() => {
                Some(
                    self.daily_totals
                        .hover_card(config, clock, &self.focus_state, &self.state),
                )
            }
            name if *name == self.context_switches.name() => Some(
                self.context_switches
                    .hover_card(config, clock, &self.focus_state, &self.state),
            ),
            _ => None,
        }
    }
}
