use sottomano_surfaces::indicator_group_identity::{IndicatorGroupIdentity, NodeName};

use self::{
    context_switches::ContextSwitches, daily_totals::DailyTotals, focus_session::FocusSessionRun,
    focus_timeline::FocusTimelineChart,
};
use crate::group_indicators::{
    indicator_drawing::NodeIcon,
    panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
};

mod context_switches;
mod daily_totals;
mod focus_session;
mod focus_timeline;
mod focus_tracker;
mod sqlite_focus_spans;
mod window_usage;

use chrono::{DateTime, Utc};
use iced::{Subscription, Task};
use sottomano_compositor_model::{
    compositor_styling_model::HeatedWindow, compositor_window_facts::WindowTitle,
    compositor_window_state::CompositorWindowState,
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::Section,
    indicator_group_identity::IndicatorGroupFamily,
    notification_toasts::ongoing_toast::OngoingToastActionButton,
};
use sottomano_system_commands::login_session_presence::logind_session_commands::perform_session_action;
use sottomano_system_readings::{
    desktop_windows_apps::terminal_emulator_windows::WindowProcesses,
    login_session_presence::{
        focus_time_ledger::{FocusSignal, ScreenEdge},
        session_power_actions::SessionAction,
    },
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
};
use sottomano_toml_config::{
    Config, panel_menus::agenda_menu::session_focus::SessionFocusConfig, severity::Severity,
};

use crate::panel_menus::agenda_menu::session_focus_group::{
    daily_totals::DailyTotalsGauge,
    focus_tracker::{FocusTracker, TrackerMessage},
    window_usage::WindowUsage,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarningSnooze {
    NotSnoozed,
    SnoozedUntil(DateTime<Utc>),
}

pub struct SessionFocusGroup {
    tracker: FocusTracker,
    snooze: WarningSnooze,
    daily_totals: DailyTotalsGauge,
}

#[derive(Debug, Clone)]
pub enum SessionFocusMessage {
    Tracker(TrackerMessage),
    BreakStarted(SessionAction),
    WarningSnoozed,
}

impl SessionFocusGroup {
    #[must_use]
    pub fn started_at(config: &SessionFocusConfig, now: DateTime<Utc>) -> Self {
        let tracker = FocusTracker::started_at(now);
        let daily_totals = DailyTotalsGauge::new(&tracker.ledger.accounted(config), now);
        Self {
            tracker,
            snooze: WarningSnooze::NotSnoozed,
            daily_totals,
        }
    }

    pub fn refresh_daily_totals(&mut self, config: &SessionFocusConfig, clock: Clock) {
        let now = clock.utc();
        if self.daily_totals.computed_at.timestamp() != now.timestamp() {
            self.recompute_daily_totals(config, now);
        }
    }

    fn recompute_daily_totals(&mut self, config: &SessionFocusConfig, now: DateTime<Utc>) {
        self.daily_totals = DailyTotalsGauge::new(&self.tracker.ledger.accounted(config), now);
    }

    pub fn record_signal(
        &mut self,
        signal: FocusSignal,
        config: &SessionFocusConfig,
        clock: Clock,
    ) -> Task<SessionFocusMessage> {
        self.update(
            SessionFocusMessage::Tracker(TrackerMessage::Signal(signal)),
            config,
            clock,
        )
    }

    pub fn load(clock: Clock) -> Task<SessionFocusMessage> {
        Task::perform(
            FocusTracker::load(clock.utc()),
            SessionFocusMessage::Tracker,
        )
    }

    pub fn subscription(config: &SessionFocusConfig) -> Subscription<SessionFocusMessage> {
        Subscription::run_with(config.idle_detection_delay, FocusTracker::idle_messages)
            .map(SessionFocusMessage::Tracker)
    }

    pub fn sleep_subscription(buses: &DesktopBuses) -> Subscription<SessionFocusMessage> {
        Subscription::run_with(buses.clone(), FocusTracker::sleep_messages)
            .map(SessionFocusMessage::Tracker)
    }

    pub fn screen_power_changed(
        &mut self,
        edge: ScreenEdge,
        config: &SessionFocusConfig,
        clock: Clock,
    ) -> Task<SessionFocusMessage> {
        self.update(
            SessionFocusMessage::Tracker(TrackerMessage::Signal(FocusSignal::ScreenPower(edge))),
            config,
            clock,
        )
    }

    pub fn refocus(
        &mut self,
        compositor: &CompositorWindowState,
        processes: &WindowProcesses,
    ) -> Task<SessionFocusMessage> {
        self.tracker
            .refocus(compositor, processes)
            .map_or_else(Task::none, |probe| {
                Task::perform(probe, SessionFocusMessage::Tracker)
            })
    }

    pub fn update(
        &mut self,
        message: SessionFocusMessage,
        config: &SessionFocusConfig,
        clock: Clock,
    ) -> Task<SessionFocusMessage> {
        match message {
            SessionFocusMessage::Tracker(message) => {
                let span_writes = self.tracker.update(message, config, clock.utc());
                self.recompute_daily_totals(config, clock.utc());
                Task::future(span_writes).discard()
            }
            SessionFocusMessage::BreakStarted(action) => logged_failure_task(
                format!("break action {action:?}"),
                perform_session_action(action),
            ),
            SessionFocusMessage::WarningSnoozed => {
                let snooze_length = config.warning_snooze;
                self.snooze = WarningSnooze::SnoozedUntil(clock.utc() + snooze_length);
                Task::none()
            }
        }
    }

    #[must_use]
    pub fn heated_windows(
        &self,
        compositor: &CompositorWindowState,
        config: &Config,
        clock: Clock,
    ) -> Vec<HeatedWindow> {
        let accounting = self
            .tracker
            .ledger
            .accounted(&config.panel_menus.agenda.session_focus);
        let now = clock.utc();
        let mut windows: Vec<_> = compositor.windows.values().collect();
        windows.sort_by_key(|window| window.id);
        windows
            .into_iter()
            .filter_map(|window| {
                let WindowTitle::Titled(title) = &window.title else {
                    return None;
                };
                let color = accounting.switch_heat_color(window.id, &config.theme.palette, now)?;
                HeatedWindow::titled(
                    window.app_id.clone(),
                    title,
                    format!("{:x}", color.to_rgba8()),
                )
            })
            .collect()
    }

    #[must_use]
    pub fn window_usage_hover_card(
        &self,
        window: u64,
        config: &Config,
        clock: Clock,
    ) -> Vec<Section> {
        let usage = WindowUsage {
            accounting: self
                .tracker
                .ledger
                .accounted(&config.panel_menus.agenda.session_focus),
            window,
        };
        usage.body(clock.utc()).into_iter().collect()
    }
}

pub(super) fn break_action_buttons() -> [OngoingToastActionButton<SessionFocusMessage>; 3] {
    [
        OngoingToastActionButton {
            button_label: "Lock screen".to_owned(),
            severity: Severity::Good,
            on_button_pressed: SessionFocusMessage::BreakStarted(SessionAction::Lock),
        },
        OngoingToastActionButton {
            button_label: "Screen off".to_owned(),
            severity: Severity::Good,
            on_button_pressed: SessionFocusMessage::BreakStarted(SessionAction::ScreenOff),
        },
        OngoingToastActionButton {
            button_label: "Snooze".to_owned(),
            severity: Severity::Warning,
            on_button_pressed: SessionFocusMessage::WarningSnoozed,
        },
    ]
}

impl<'model> PanelNode<'model> for &'model SessionFocusGroup {
    type Message = SessionFocusMessage;
    type Interaction = SessionFocusMessage;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::SessionFocus.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Crosshair(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let session_focus = *self;
        vec![
            ErasedIndicator(FocusTimelineChart { session_focus }).into(),
            ErasedIndicator(DailyTotals { session_focus }).into(),
            ErasedIndicator(ContextSwitches { session_focus }).into(),
        ]
    }
}

impl<'model> IndicatorGroup<'model> for &'model SessionFocusGroup {
    type Headline = ErasedIndicator<FocusSessionRun<'model>>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::SessionFocus)
    }

    fn headline(&self) -> ErasedIndicator<FocusSessionRun<'model>> {
        ErasedIndicator(FocusSessionRun {
            session_focus: self,
        })
    }
}
