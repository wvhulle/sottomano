use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use chrono::{DateTime, Utc};
use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription, Task};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState, IndicatorNode,
    KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::shown_hover_card::AlertWatch,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::focus_indicators::FocusIndicatorKey,
};
pub use sottomano_system_readings::login_session_presence::focus_time_ledger::FocusSignal;
use sottomano_system_readings::login_session_presence::session_power_actions::SessionAction;
use sottomano_toml_config::{Config, panel_menus::agenda_menu::focus_session::FocusSessionConfig};

pub use self::focus_tracker::TrackerMessage;
use self::{
    context_switches::ContextSwitches,
    daily_totals::{DailyTotals, DailyTotalsGauge},
    focus_session::{FocusSession, FocusSessionRun},
    focus_timeline::FocusTimelineChart,
    focus_tracker::FocusTracker,
};

mod context_switches;
mod daily_totals;
mod focus_alerts;
mod focus_session;
mod focus_timeline;
mod focus_tracker;
mod focus_tracking;
mod sqlite_focus_spans;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarningSnooze {
    NotSnoozed,
    SnoozedUntil(DateTime<Utc>),
}

pub struct SessionFocusState {
    pub tracker: FocusTracker,
    pub snooze: WarningSnooze,
    pub daily_totals: DailyTotalsGauge,
}

pub struct SessionFocusGroup {
    pub focus_state: SessionFocusState,
    pub indicators: ChildNodes<SessionFocusGroup>,
    pub state: GroupState,
}

#[derive(Clone, Copy)]
pub struct SessionFocusInput<'parent> {
    pub focus_session: FocusSession<'parent>,
    pub daily_totals: &'parent DailyTotalsGauge,
    pub group_state: &'parent GroupState,
    pub now: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub enum FocusIndicatorMessage {
    BreakStarted(SessionAction),
    WarningSnoozed,
}

#[derive(Debug, Clone)]
pub enum SessionFocusMessage {
    Tracker(TrackerMessage),
    Indicator(KeyedChildEvent<FocusIndicatorKey, FocusIndicatorMessage>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<FocusIndicatorKey, FocusIndicatorMessage>> for SessionFocusMessage {
    fn from(event: KeyedChildEvent<FocusIndicatorKey, FocusIndicatorMessage>) -> Self {
        SessionFocusMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for SessionFocusMessage {
    fn from(message: NodeStateMessage) -> Self {
        SessionFocusMessage::State(message)
    }
}

impl Index<FocusIndicatorKey> for SessionFocusGroup {
    type Output = dyn IndicatorNode<SessionFocusGroup>;

    fn index(&self, key: FocusIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for SessionFocusGroup {
    type ChildKey = FocusIndicatorKey;
    type Child = dyn IndicatorNode<SessionFocusGroup>;
    type ChildMessage = FocusIndicatorMessage;
    type ChildInput<'parent> = SessionFocusInput<'parent>;
    type Message = SessionFocusMessage;

    fn child_keys(&self) -> impl Iterator<Item = FocusIndicatorKey> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for SessionFocusGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::SessionFocus.title())
    }
}

impl SessionFocusGroup {
    #[must_use]
    pub fn started_at(config: &FocusSessionConfig, clock: Clock) -> Self {
        let tracker = FocusTracker::started_at(clock.utc());
        let daily_totals = DailyTotalsGauge::new(&tracker.ledger.accounted(config), clock.utc());
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::SessionFocus));
        Self {
            focus_state: SessionFocusState {
                tracker,
                snooze: WarningSnooze::NotSnoozed,
                daily_totals,
            },
            indicators: ChildNodes::default()
                .toasting(
                    &state,
                    FocusIndicatorKey::CurrentFocus,
                    AlertWatch::Unwatched,
                    FocusSessionRun::default(),
                )
                .toasting(
                    &state,
                    FocusIndicatorKey::Timeline,
                    AlertWatch::Unwatched,
                    FocusTimelineChart::default(),
                )
                .toasting(
                    &state,
                    FocusIndicatorKey::DailyBudget,
                    AlertWatch::Unwatched,
                    DailyTotals::default(),
                )
                .quiet(
                    &state,
                    FocusIndicatorKey::ContextSwitches,
                    ContextSwitches::default(),
                ),
            state,
        }
    }

    fn input<'node>(&'node self, config: &'node Config, clock: Clock) -> SessionFocusInput<'node> {
        SessionFocusInput {
            focus_session: self.focus_state.focus_session(config),
            daily_totals: &self.focus_state.daily_totals,
            group_state: &self.state,
            now: clock.utc(),
        }
    }

    fn raised_alerts(&mut self, config: &Config, clock: Clock) -> NodeAction<SessionFocusMessage> {
        let input = SessionFocusInput {
            focus_session: self.focus_state.focus_session(config),
            daily_totals: &self.focus_state.daily_totals,
            group_state: &self.state,
            now: clock.utc(),
        };
        self.indicators
            .all_readings_changed(input, &self.state, config, clock)
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, SessionFocusMessage>> {
        self.indicators.menu_rows(
            self.input(config, clock),
            &self.state,
            config,
            clock,
            layout,
        )
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, SessionFocusMessage> {
        let input = self.input(config, clock);
        let icon = IconGlyph::from(Phosphor::UserFocus(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color);
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon,
                value: self
                    .indicators
                    .value(FocusIndicatorKey::CurrentFocus, input, config, clock),
                gestures: NodeGestures::default(),
            },
            input,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        let headline = NodeName::Named(FocusIndicatorKey::CurrentFocus.to_string().into());
        self.indicators.named_card(
            self.state.headline_row(row, &headline),
            self.input(config, clock),
            config,
            clock,
        )
    }

    pub fn update(
        &mut self,
        message: SessionFocusMessage,
        config: &Config,
        clock: Clock,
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
            SessionFocusMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(FocusIndicatorMessage::BreakStarted(action)) => action.into(),
                ChildEvent::Node(FocusIndicatorMessage::WarningSnoozed) => {
                    self.focus_state.snooze =
                        WarningSnooze::SnoozedUntil(clock.utc() + focus_config.warning_snooze);
                    self.raised_alerts(config, clock)
                }
                ChildEvent::State(message) => {
                    self.indicators
                        .child_state_changed(key, message, &self.state)
                }
            },
            SessionFocusMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self, config: &Config) -> Subscription<SessionFocusMessage> {
        Subscription::run_with(
            config.panel_menus.agenda.focus_session.idle_detection_delay,
            FocusTracker::idle_messages,
        )
        .map(SessionFocusMessage::Tracker)
    }
}
