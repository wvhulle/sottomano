use std::time::SystemTime;

use iced::Task;
use sottomano_system_readings::{
    desktop_notifications::notification_data::{NotificationBody, NotificationData},
    desktop_windows_apps::{terminal_pairing::WindowProcesses, window_edge_placement::Placement},
};
use sottomano_toml_config::Config;

use super::super::{
    NotificationLayer,
    toast_lifecycle::{BodyClick, EventSource, ToastContent, ToastKind},
};
use crate::{
    background_runtime::clock::Clock,
    notification_toasts::{
        ToastLayerHost,
        ongoing_toast::{offered_button_actions, routed_button_actions},
        toast_identity::ToastId,
        toast_notice::{ActionableToastNotice, ToastNotice},
    },
};

impl<Routed: ToastLayerHost> NotificationLayer<Routed> {
    pub fn show_shell_notices<Interaction>(
        &mut self,
        notices: Vec<ToastNotice<Interaction>>,
        placement: &Placement,
        window_processes: &WindowProcesses,
        config: &Config,
        clock: Clock,
    ) -> Task<Routed>
    where
        Routed: From<Interaction>,
    {
        let shown: Vec<Task<Routed>> = notices
            .into_iter()
            .map(|notice| {
                let notice_toast = shell_notice_content(notice, clock.wall);
                self.admit(notice_toast, placement, window_processes, config, clock)
            })
            .collect();
        Task::batch(shown)
    }

    pub fn show_actionable_notice<Interaction, ActionMessage>(
        &mut self,
        actionable: ActionableToastNotice<Interaction, ActionMessage>,
        placement: &Placement,
        window_processes: &WindowProcesses,
        config: &Config,
        clock: Clock,
    ) -> Task<Routed>
    where
        Routed: From<Interaction> + From<ActionMessage>,
    {
        let plain_toast = shell_notice_content(actionable.notice, clock.wall);
        let actionable_toast = ToastContent {
            data: NotificationData {
                actions: offered_button_actions(&actionable.action_buttons),
                ..plain_toast.data
            },
            routed_actions: routed_button_actions(actionable.action_buttons, Routed::from),
            ..plain_toast
        };
        self.admit(actionable_toast, placement, window_processes, config, clock)
    }
}

fn shell_notice_content<Routed, Interaction>(
    notice: ToastNotice<Interaction>,
    noticed_at: SystemTime,
) -> ToastContent<Routed>
where
    Routed: From<Interaction>,
{
    let data = NotificationData {
        body: NotificationBody::from(&notice.body),
        category: notice.category,
        sound_request: notice.sound,
        ..NotificationData::shell_notification(notice.summary_text)
    };
    ToastContent {
        id: ToastId::ShellNotice(notice.summary_text.to_owned()),
        data,
        kind: ToastKind::Event {
            at: noticed_at,
            source: EventSource::ShellNotice {
                glyph: notice.glyph,
            },
        },
        body_click: BodyClick::Shell(Box::new(Routed::from(notice.on_body_clicked))),
        routed_actions: Vec::new(),
    }
}
