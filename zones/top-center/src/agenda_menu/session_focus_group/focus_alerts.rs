use sottomano_panel_nodes::group_indicators::node_tree::{CardedNode, NodeAction};
use sottomano_surfaces::{
    background_runtime::clock::Clock, notification_toasts::ongoing_toast::OngoingToastActionButton,
};
use sottomano_system_readings::login_session_presence::session_power_actions::SessionAction;
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    FocusAlertMessage, SessionFocusGroup, SessionFocusMessage, WarningSnooze,
    context_switches::ContextSwitches, focus_timeline::FocusTimelineChart,
};

pub(super) fn break_action_buttons() -> [OngoingToastActionButton<FocusAlertMessage>; 3] {
    [
        OngoingToastActionButton {
            button_label: "Lock screen".to_owned(),
            severity: Severity::Good,
            on_button_pressed: FocusAlertMessage::BreakStarted(SessionAction::Lock),
        },
        OngoingToastActionButton {
            button_label: "Screen off".to_owned(),
            severity: Severity::Good,
            on_button_pressed: FocusAlertMessage::BreakStarted(SessionAction::ScreenOff),
        },
        OngoingToastActionButton {
            button_label: "Snooze".to_owned(),
            severity: Severity::Warning,
            on_button_pressed: FocusAlertMessage::WarningSnoozed,
        },
    ]
}

impl SessionFocusGroup {
    pub(super) fn raised_alerts(
        &mut self,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SessionFocusMessage> {
        let focus_state = &self.focus_state;
        let locale = config.calendar.locale;
        NodeAction::Batch(vec![
            self.focus_session_run
                .state
                .raised(
                    &focus_state.focus_session(config).alert(clock, locale),
                    &self.focus_session_run.name(),
                    config,
                    clock,
                    &self.state,
                )
                .map(SessionFocusMessage::FocusSessionRun),
            self.focus_timeline
                .state
                .raised(
                    &FocusTimelineChart::alert(focus_state, config, clock),
                    &self.focus_timeline.name(),
                    config,
                    clock,
                    &self.state,
                )
                .map(SessionFocusMessage::FocusTimeline),
            self.daily_totals
                .state
                .raised(
                    &focus_state.daily_totals.alert(),
                    &self.daily_totals.name(),
                    config,
                    clock,
                    &self.state,
                )
                .map(SessionFocusMessage::DailyTotals),
            self.context_switches
                .state
                .raised(
                    &ContextSwitches::alert(focus_state, config, clock),
                    &self.context_switches.name(),
                    config,
                    clock,
                    &self.state,
                )
                .map(SessionFocusMessage::ContextSwitches),
        ])
    }

    pub(super) fn alert_pressed(
        &mut self,
        message: &FocusAlertMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SessionFocusMessage> {
        match message {
            FocusAlertMessage::BreakStarted(action) => (*action).into(),
            FocusAlertMessage::WarningSnoozed => {
                self.focus_state.snooze = WarningSnooze::SnoozedUntil(
                    clock.utc() + config.panel_menus.agenda.focus_session.warning_snooze,
                );
                self.raised_alerts(config, clock)
            }
            FocusAlertMessage::State(_) => NodeAction::None,
        }
    }
}
