use sottomano_panel_nodes::group_indicators::node_tree::ChildEvent;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    notification_toasts::{action_looks::ActionTone, ongoing_toast::ToastActionButton},
};
use sottomano_system_readings::login_session_presence::session_power_actions::SessionAction;

use super::FocusIndicatorMessage;

pub(super) fn break_action_buttons() -> [ToastActionButton<ChildEvent<FocusIndicatorMessage>>; 3] {
    [
        ToastActionButton {
            glyph: Phosphor::Lock(Weight::Regular).into(),
            tone: ActionTone::Affirmative,
            button_label: "Lock screen".to_owned(),
            on_button_pressed: ChildEvent::Node(FocusIndicatorMessage::BreakStarted(
                SessionAction::Lock,
            )),
        },
        ToastActionButton {
            glyph: Phosphor::Moon(Weight::Regular).into(),
            tone: ActionTone::Affirmative,
            button_label: "Screen off".to_owned(),
            on_button_pressed: ChildEvent::Node(FocusIndicatorMessage::BreakStarted(
                SessionAction::ScreenOff,
            )),
        },
        ToastActionButton {
            glyph: Phosphor::BellSimpleZ(Weight::Regular).into(),
            tone: ActionTone::Cautious,
            button_label: "Snooze".to_owned(),
            on_button_pressed: ChildEvent::Node(FocusIndicatorMessage::WarningSnoozed),
        },
    ]
}
