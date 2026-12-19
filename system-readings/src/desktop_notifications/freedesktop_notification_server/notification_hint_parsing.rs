use std::collections::HashMap;

use sottomano_compositor_model::compositor_ids::WindowId;
use sottomano_ctl::system_ids::ProcessId;
use sottomano_toml_config::severity::Severity;
use uom::si::{f64::Ratio, ratio::percent};
use zbus::OwnedVariant;

use super::{NIRI_WINDOW_ID_HINT, TERMINAL_SHELL_PID_HINT, WINDOW_ID_HINT};
use crate::{
    desktop_notifications::{
        notification_data::{
            CompositorWindowText, NotifAction, NotificationProgress, ReplyPrompt, SenderWindowHint,
            action_key_severity,
        },
        spec_hints::hint_str,
    },
    system_protocol_clients::dbus_desktop_buses::prop,
};

pub(super) fn parse_actions(actions: &[String]) -> Vec<NotifAction> {
    actions
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| NotifAction {
            key: pair[0].clone(),
            label: pair[1].clone(),
            severity: action_key_severity(pair[0].as_str()),
        })
        .collect()
}

pub(crate) fn parse_urgency(hints: &HashMap<String, OwnedVariant>) -> Severity {
    match prop::<u8>(hints, "urgency") {
        Some(0) => Severity::Quiet,
        Some(2) => Severity::Critical,
        _ => Severity::Normal,
    }
}

pub(super) fn hinted_window_text(hints: &HashMap<String, OwnedVariant>) -> CompositorWindowText {
    match hint_str(hints, WINDOW_ID_HINT) {
        Some(window_text) => CompositorWindowText::Sent(window_text),
        None => CompositorWindowText::Unsent,
    }
}

pub(super) fn hinted_window_id(hints: &HashMap<String, OwnedVariant>) -> Option<WindowId> {
    hint_window_id(hints, WINDOW_ID_HINT).or_else(|| hint_window_id(hints, NIRI_WINDOW_ID_HINT))
}

fn hint_window_id(hints: &HashMap<String, OwnedVariant>, key: &str) -> Option<WindowId> {
    let signed_window_id = prop::<i32>(hints, key)?;
    u64::try_from(signed_window_id)
        .inspect_err(|_| {
            tracing::warn!("notifications: hint {key} has negative window id {signed_window_id}");
        })
        .ok()
        .map(WindowId::from)
}

pub(super) fn hinted_terminal_shell(hints: &HashMap<String, OwnedVariant>) -> SenderWindowHint {
    match prop::<i32>(hints, TERMINAL_SHELL_PID_HINT) {
        Some(shell_pid) => match ProcessId::try_from(shell_pid) {
            Ok(shell_pid) => SenderWindowHint::TerminalShell(shell_pid),
            Err(not_a_process) => {
                tracing::debug!(error = %not_a_process, "notification hints no terminal shell");
                SenderWindowHint::Unhinted
            }
        },
        None => SenderWindowHint::Unhinted,
    }
}

pub(crate) fn hint_progress(hints: &HashMap<String, OwnedVariant>) -> NotificationProgress {
    match prop::<i32>(hints, "value") {
        Some(percent_value) => NotificationProgress::Measured(clamped_progress(percent_value)),
        None => NotificationProgress::Unmeasured,
    }
}

fn clamped_progress(percent_value: i32) -> Ratio {
    Ratio::new::<percent>(f64::from(percent_value.clamp(0, 100)))
}

pub(super) fn reply_prompt(
    action: Option<&NotifAction>,
    hints: &HashMap<String, OwnedVariant>,
) -> ReplyPrompt {
    let Some(action) = action else {
        return ReplyPrompt::NotOffered;
    };
    ReplyPrompt::Offered {
        placeholder: hint_str(hints, "x-kde-reply-placeholder-text")
            .unwrap_or_else(|| action.label.clone()),
        submit: hint_str(hints, "x-kde-reply-submit-button-text")
            .unwrap_or_else(|| "Send".to_owned()),
    }
}
