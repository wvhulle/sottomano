use std::time::SystemTime;

use iced::Task;
use sottomano_system_readings::{
    desktop_notifications::notification_data::{NotificationBody, NotificationData},
    desktop_windows_apps::{
        terminal_emulator_windows::WindowProcesses, window_edge_placement::Placement,
    },
};
use sottomano_toml_config::Config;

use super::super::{
    NotificationLayer,
    toast_lifecycle::{BodyClick, EventSource, ToastContent, ToastKind},
};
use crate::{
    background_runtime::clock::Clock,
    notification_toasts::{ToastLayerHost, toast_notice::ToastNotice},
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
                let notice_toast = self.shell_notice_content(notice, clock.wall);
                self.admit(notice_toast, placement, window_processes, config, clock)
            })
            .collect();
        Task::batch(shown)
    }

    fn shell_notice_content<Interaction>(
        &self,
        notice: ToastNotice<Interaction>,
        noticed_at: SystemTime,
    ) -> ToastContent<Routed>
    where
        Routed: From<Interaction>,
    {
        let toast_id = self.fresh_shell_toast_id();
        let data = NotificationData {
            body: NotificationBody::from(&notice.body),
            category: notice.category,
            sound_request: notice.sound,
            ..NotificationData::shell_notification(toast_id, notice.summary_text)
        };
        ToastContent {
            data,
            kind: ToastKind::Event {
                at: noticed_at,
                source: EventSource::ShellNotice {
                    glyph: notice.glyph,
                },
            },
            body_click: BodyClick::Shell(Box::new(Routed::from(notice.on_body_clicked))),
        }
    }
}
