use std::time::SystemTime;

use maud::html;
use sottomano_app_integration::{
    program_icons::theme_icon_name, shell_integration::shell_reports::FinishedCommand,
};
use sottomano_system_ids::ProcessId;
use sottomano_system_readings::desktop_notifications::{
    notification_data::{
        ActionMeaning, NotifAction, NotificationBody, NotificationData, SenderWindowHint,
    },
    spec_hints::{IconReference, SpecAppIcon},
};
use sottomano_toml_config::{friendly_duration::friendly_duration_text, severity::Severity};

use super::super::{NotificationLayer, toast_lifecycle::ToastContent};
use crate::notification_toasts::{
    ToastLayerHost, ongoing_toast::ToastBody, toast_identity::ToastId,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CommandOutcome {
    Succeeded,
    Failed { exit_code: i32 },
}

fn window_action(key: &str, label: &str, meaning: ActionMeaning) -> NotifAction {
    NotifAction {
        key: key.to_owned(),
        label: label.to_owned(),
        meaning,
    }
}

impl<Routed: ToastLayerHost> NotificationLayer<Routed> {
    #[must_use]
    pub fn command_finished_toast(
        &self,
        shell_pid: ProcessId,
        program: &str,
        finished: &FinishedCommand,
        raised_at: SystemTime,
    ) -> ToastContent<Routed> {
        let ran_for = friendly_duration_text(finished.duration);
        let outcome = match finished.exit_code {
            0 => CommandOutcome::Succeeded,
            exit_code => CommandOutcome::Failed { exit_code },
        };
        let summary = match outcome {
            CommandOutcome::Succeeded => program.to_owned(),
            CommandOutcome::Failed { .. } => format!("{program} failed"),
        };
        let status = match outcome {
            CommandOutcome::Succeeded => format!("Done in {ran_for}"),
            CommandOutcome::Failed { exit_code } => format!("Exit {exit_code} after {ran_for}"),
        };
        let severity = match outcome {
            CommandOutcome::Succeeded => Severity::Normal,
            CommandOutcome::Failed { .. } => Severity::Critical,
        };
        let data = NotificationData {
            severity,
            app_icon: match theme_icon_name(program) {
                Some(icon_name) => {
                    SpecAppIcon::Given(IconReference::ThemeName(icon_name.to_owned()))
                }
                None => SpecAppIcon::Absent,
            },
            body: NotificationBody::from(ToastBody::from(html! {
                pre { (finished.command_line) }
                (status)
            })),
            actions: vec![
                window_action("move", "Move here", ActionMeaning::MoveWindow),
                window_action("quit", "Quit", ActionMeaning::Quit),
            ],
            window_id_hint: SenderWindowHint::TerminalShell(shell_pid),
            ..NotificationData::shell_notification(summary)
        };
        ToastContent::finished_command(
            ToastId::FinishedCommand {
                shell: shell_pid,
                command_line: finished.command_line.clone(),
            },
            data,
            raised_at,
        )
    }
}
