use sottomano_panel_nodes::group_indicators::node_tree::ChildEvent;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    notification_toasts::ongoing_toast::ToastActionButton,
};
use sottomano_system_readings::{
    desktop_notifications::notification_data::ActionButtonTone,
    login_session_presence::session_power_actions::SessionAction,
};

use super::FocusIndicatorMessage;

pub(super) fn break_action_buttons() -> [ToastActionButton<ChildEvent<FocusIndicatorMessage>>; 3] {
    [
        ToastActionButton {
            glyph: Phosphor::Lock(Weight::Regular).into(),
            button_label: "Lock screen".to_owned(),
            tone: ActionButtonTone::Affirmative,
            on_button_pressed: ChildEvent::Node(FocusIndicatorMessage::BreakStarted(
                SessionAction::Lock,
            )),
        },
        ToastActionButton {
            glyph: Phosphor::Moon(Weight::Regular).into(),
            button_label: "Screen off".to_owned(),
            tone: ActionButtonTone::Affirmative,
            on_button_pressed: ChildEvent::Node(FocusIndicatorMessage::BreakStarted(
                SessionAction::ScreenOff,
            )),
        },
        ToastActionButton {
            glyph: Phosphor::BellSimpleZ(Weight::Regular).into(),
            button_label: "Snooze".to_owned(),
            tone: ActionButtonTone::Cautious,
            on_button_pressed: ChildEvent::Node(FocusIndicatorMessage::WarningSnoozed),
        },
    ]
}
