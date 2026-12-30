use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use chrono::{DateTime, Utc};
use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, IndicatorNode,
    KeyedChildEvent, KeyedGroupMessage, NodeAction, NodeGestures, NodeStateMessage,
    group_state_changed, indicator_state_changed, panel_node::PanelNode, toasting_indicator,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::shown_hover_card::AlertWatch,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::focus_indicators::FocusIndicatorKey,
    menu_handles::menu_group_keys::AgendaGroupKey,
};
pub use sottomano_system_readings::login_session_presence::focus_time_ledger::FocusSignal;
use sottomano_system_readings::login_session_presence::session_power_actions::SessionAction;
use sottomano_toml_config::Config;

pub use self::focus_tracker::TrackerMessage;
use self::{
    context_switches::ContextSwitches, daily_totals::DailyTotals,
    daily_totals_gauge::DailyTotalsGauge, focus_session::FocusSession,
    focus_session_run::FocusSessionRun, focus_timeline::FocusTimelineChart,
    focus_tracker::FocusTracker,
};
use crate::agenda_menu::{AgendaInput, AgendaMenu, menu_routing::AgendaMenuMessage};

mod context_switches;
mod daily_totals;
mod daily_totals_gauge;
mod focus_alerts;
mod focus_session;
mod focus_session_run;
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
    pub indicators: BTreeMap<FocusIndicatorKey, Box<dyn IndicatorNode<SessionFocusGroup>>>,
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for SessionFocusGroup {
    type ChildKey = FocusIndicatorKey;
    type Child = dyn IndicatorNode<SessionFocusGroup>;
    type ChildMessage = FocusIndicatorMessage;
    type ChildInput<'parent> = SessionFocusInput<'parent>;
    type Message = SessionFocusMessage;

    fn child_keys(&self) -> impl Iterator<Item = FocusIndicatorKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for SessionFocusGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::SessionFocus.title())
    }
}

impl Default for SessionFocusGroup {
    fn default() -> Self {
        let state = GroupState::default();
        Self {
            indicators: {
                let indicators: [(FocusIndicatorKey, Box<dyn IndicatorNode<SessionFocusGroup>>);
                    4] = [
                    (
                        FocusIndicatorKey::CurrentFocus,
                        toasting_indicator(AlertWatch::Unwatched, FocusSessionRun::default()),
                    ),
                    (
                        FocusIndicatorKey::Timeline,
                        toasting_indicator(AlertWatch::Unwatched, FocusTimelineChart::default()),
                    ),
                    (
                        FocusIndicatorKey::DailyBudget,
                        toasting_indicator(AlertWatch::Unwatched, DailyTotals::default()),
                    ),
                    (
                        FocusIndicatorKey::ContextSwitches,
                        Box::new(ContextSwitches::default()),
                    ),
                ];
                BTreeMap::from(indicators)
            },
            state,
        }
    }
}

fn focus_input<'node>(
    input: AgendaInput<'node>,
    group_state: &'node GroupState,
) -> SessionFocusInput<'node> {
    SessionFocusInput {
        focus_session: input.session_focus.focus_session(input.config),
        daily_totals: &input.session_focus.daily_totals,
        group_state,
        now: input.clock.utc(),
    }
}

impl GroupNode for SessionFocusGroup {
    type Parent = AgendaMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: AgendaInput<'node>) -> SessionFocusInput<'node> {
        focus_input(input, &self.state)
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::UserFocus(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        input: AgendaInput<'node>,
        config: &'node Config,
        clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        let input = self.child_input(input);
        let icon = self
            .node_glyph()
            .view(config.theme.font.icon_size_px, text_color);
        GroupHeadline {
            title: self.to_string(),
            icon,
            value: self[FocusIndicatorKey::CurrentFocus].headline_value(
                FocusIndicatorKey::CurrentFocus,
                input,
                config,
                clock,
            ),
            gestures: NodeGestures::default(),
        }
    }

    fn headline_card<'node>(
        &'node self,
        input: AgendaInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        self[FocusIndicatorKey::CurrentFocus].hover_card(self.child_input(input), config, clock)
    }

    fn subscription(
        &self,
        _input: AgendaInput<'_>,
        _config: &Config,
    ) -> Subscription<SessionFocusMessage> {
        Subscription::none()
    }

    fn update(
        &mut self,
        group_key: &AgendaGroupKey,
        message: SessionFocusMessage,
        input: AgendaInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SessionFocusMessage> {
        match message {
            SessionFocusMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(FocusIndicatorMessage::BreakStarted(action)) => action.into(),
                ChildEvent::Node(FocusIndicatorMessage::WarningSnoozed) => {
                    self.parent_reading_changed(group_key, input, config, clock)
                }
                ChildEvent::State(message) => indicator_state_changed(
                    &mut self.indicators,
                    key,
                    message,
                    group_key,
                    &self.state,
                ),
            },
            SessionFocusMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
            SessionFocusMessage::Tracker(_) => {
                self.parent_reading_changed(group_key, input, config, clock)
            }
        }
    }

    fn parent_reading_changed(
        &mut self,
        group_key: &AgendaGroupKey,
        input: AgendaInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SessionFocusMessage> {
        Self::readings_changed(
            &mut self.indicators,
            |_key| true,
            focus_input(input, &self.state),
            group_key,
            config,
            clock,
        )
    }
}

impl From<KeyedGroupMessage<AgendaGroupKey, SessionFocusMessage>> for AgendaMenuMessage {
    fn from(keyed: KeyedGroupMessage<AgendaGroupKey, SessionFocusMessage>) -> Self {
        AgendaMenuMessage::SessionFocus(keyed.message)
    }
}

impl TryFrom<AgendaMenuMessage> for SessionFocusMessage {
    type Error = AgendaMenuMessage;

    fn try_from(message: AgendaMenuMessage) -> Result<Self, AgendaMenuMessage> {
        match message {
            AgendaMenuMessage::SessionFocus(message) => Ok(message),
            other => Err(other),
        }
    }
}
