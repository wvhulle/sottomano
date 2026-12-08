use sottomano_panel_nodes::group_indicators::node_tree::{CardedNode, NodeAction};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    notification_toasts::ongoing_toast::OngoingToastActionButton,
};
use sottomano_system_commands::login_session_presence::logind_session_commands::perform_session_action;
use sottomano_system_readings::login_session_presence::session_power_actions::SessionAction;
use sottomano_toml_config::{Config, severity::Severity};

use super::{FocusAlertMessage, SessionFocusGroup, SessionFocusMessage, WarningSnooze};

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
        &self,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SessionFocusMessage> {
        let readings = &self.readings;
        let locale = config.calendar.locale;
        NodeAction::Batch(vec![
            self.focus_session_run
                .state
                .raised(
                    readings.focus_session(config).alert(clock, locale),
                    &self.focus_session_run.name(),
                    config,
                    clock,
                    &self.state,
                )
                .map(SessionFocusMessage::FocusSessionRun),
            self.focus_timeline
                .state
                .raised(
                    self.focus_timeline.alert(readings, config, clock),
                    &self.focus_timeline.name(),
                    config,
                    clock,
                    &self.state,
                )
                .map(SessionFocusMessage::FocusTimeline),
            self.daily_totals
                .state
                .raised(
                    readings.daily_totals.alert(),
                    &self.daily_totals.name(),
                    config,
                    clock,
                    &self.state,
                )
                .map(SessionFocusMessage::DailyTotals),
            self.context_switches
                .state
                .raised(
                    self.context_switches.alert(readings, config, clock),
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
        message: FocusAlertMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SessionFocusMessage> {
        match message {
            FocusAlertMessage::BreakStarted(action) => logged_failure_task(
                format!("break action {action:?}"),
                perform_session_action(action),
            )
            .into(),
            FocusAlertMessage::WarningSnoozed => {
                self.readings.snooze = WarningSnooze::SnoozedUntil(
                    clock.utc() + config.panel_menus.agenda.session_focus.warning_snooze,
                );
                self.raised_alerts(config, clock)
            }
            FocusAlertMessage::State(_) => NodeAction::None,
        }
    }
}
