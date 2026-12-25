use sottomano_panel_nodes::group_indicators::node_tree::{CardedNode, NodeAction};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    notification_toasts::ongoing_toast::ToastActionButton,
};
use sottomano_system_readings::{
    desktop_notifications::notification_data::ActionButtonTone,
    login_session_presence::session_power_actions::SessionAction,
};
use sottomano_toml_config::Config;

use super::{
    FocusAlertMessage, SessionFocusGroup, SessionFocusMessage, WarningSnooze,
    context_switches::ContextSwitches, focus_timeline::FocusTimelineChart,
};

pub(super) fn break_action_buttons() -> [ToastActionButton<FocusAlertMessage>; 3] {
    [
        ToastActionButton {
            glyph: Phosphor::Lock(Weight::Regular).into(),
            button_label: "Lock screen".to_owned(),
            tone: ActionButtonTone::Affirmative,
            on_button_pressed: FocusAlertMessage::BreakStarted(SessionAction::Lock),
        },
        ToastActionButton {
            glyph: Phosphor::Moon(Weight::Regular).into(),
            button_label: "Screen off".to_owned(),
            tone: ActionButtonTone::Affirmative,
            on_button_pressed: FocusAlertMessage::BreakStarted(SessionAction::ScreenOff),
        },
        ToastActionButton {
            glyph: Phosphor::BellSimpleZ(Weight::Regular).into(),
            button_label: "Snooze".to_owned(),
            tone: ActionButtonTone::Cautious,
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
                .observed(
                    ContextSwitches::severity(focus_state, config, clock),
                    config,
                    clock,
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
