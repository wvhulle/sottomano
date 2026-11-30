use iced::Task;
use sottomano_system_readings::desktop_notifications::notification_data::{
    NotificationBody, NotificationData,
};

use super::super::{
    NotificationLayer, ToastContext,
    toast_lifecycle::{BodyClick, EventSource, ToastContent, ToastKind},
};
use crate::notification_toasts::{ToastLayerHost, toast_notice::ToastNotice};

impl<Routed: ToastLayerHost> NotificationLayer<Routed> {
    pub fn show_shell_notices<Interaction>(
        &mut self,
        notices: Vec<ToastNotice<Interaction>>,
        context: &ToastContext,
    ) -> Task<Routed>
    where
        Routed: From<Interaction>,
    {
        let shown: Vec<Task<Routed>> = notices
            .into_iter()
            .map(|notice| self.show_shell_notice(notice, context))
            .collect();
        Task::batch(shown)
    }

    fn show_shell_notice<Interaction>(
        &mut self,
        notice: ToastNotice<Interaction>,
        context: &ToastContext,
    ) -> Task<Routed>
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
        self.serve(
            ToastContent {
                data,
                kind: ToastKind::Event {
                    at: context.clock.wall,
                    source: EventSource::ShellNotice {
                        glyph: notice.glyph,
                    },
                },
                body_click: BodyClick::Shell(Box::new(Routed::from(notice.on_body_clicked))),
            },
            context,
        )
    }
}
