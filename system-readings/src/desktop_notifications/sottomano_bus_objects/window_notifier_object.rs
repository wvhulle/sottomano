use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

use maud::html;
use sottomano_app_integration::program_icons::theme_icon_name;
use sottomano_ctl::window_notifications::{
    NotificationSection, NotificationSeverity, SectionStyle, TitledWindow, WindowNotification,
};
use sottomano_toml_config::severity::Severity;
use tokio::sync::{OnceCell, mpsc};
use zbus::{Connection, fdo, fdo::DBusProxy, message::Header};

use crate::{
    desktop_notifications::{
        freedesktop_notification_server::sender_process,
        notification_data::{
            NotifAction, NotificationBody, NotificationData, NotifyingAppName, SenderWindowHint,
            ServerEvent, action_key_severity,
        },
        spec_hints::{IconReference, SpecAppIcon},
    },
    login_session_presence::sender_login_origin::LoginSessionLookup,
    system_protocol_clients::{
        dbus_desktop_buses::OwnerProcess, procfs_process_ancestry::process_ancestry,
    },
};

pub(crate) struct WindowNotifierObject {
    pub(crate) next_id: Arc<AtomicU32>,
    pub(crate) events: mpsc::Sender<ServerEvent>,
    pub(crate) bus_proxy: Arc<OnceCell<DBusProxy<'static>>>,
    pub(crate) login_sessions: Arc<LoginSessionLookup>,
}

fn rendered_sections(sections: &[NotificationSection]) -> NotificationBody {
    if sections.is_empty() {
        return NotificationBody::Bodiless;
    }
    let markup = html! {
        @for (position, section) in sections.iter().enumerate() {
            @if position > 0 { "\n" }
            @match section.style {
                SectionStyle::Text => (section.text),
                SectionStyle::Code => pre { (section.text) },
                SectionStyle::Quote => i { (section.text) },
            }
        }
    };
    NotificationBody::Text(markup.into_string())
}

impl WindowNotifierObject {
    async fn issue(
        &self,
        notification: WindowNotification,
        window_id_hint: SenderWindowHint,
        connection: &Connection,
        header: &Header<'_>,
    ) -> fdo::Result<u32> {
        let sender = sender_process(&self.bus_proxy, connection, header).await;
        let sender_login = self.login_sessions.sender_login_origin(sender).await;
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let icon_name = theme_icon_name(&notification.program).unwrap_or(&notification.program);
        let data = NotificationData {
            id,
            app_name: NotifyingAppName::Named(notification.program.clone()),
            app_icon: SpecAppIcon::Given(IconReference::ThemeName(icon_name.to_owned())),
            summary: notification.summary,
            body: rendered_sections(&notification.sections),
            actions: notification
                .actions
                .into_iter()
                .map(|choice| NotifAction {
                    severity: action_key_severity(&choice.key),
                    key: choice.key,
                    label: choice.label,
                })
                .collect(),
            severity: match notification.severity {
                NotificationSeverity::Quiet => Severity::Quiet,
                NotificationSeverity::Normal => Severity::Normal,
                NotificationSeverity::Critical => Severity::Critical,
            },
            window_id_hint,
            focused_window: notification.focused_window,
            sender_ancestry: match sender {
                OwnerProcess::Identified(pid) => process_ancestry(pid),
                OwnerProcess::Unidentified => Vec::new(),
            },
            sender,
            sender_login,
            ..NotificationData::default()
        };
        self.events
            .send(ServerEvent::Notify(Box::new(data)))
            .await
            .map_err(|closed| fdo::Error::Failed(closed.to_string()))?;
        Ok(id)
    }
}

#[zbus::interface(name = "work.sottomano.Notify1")]
impl WindowNotifierObject {
    async fn notify(
        &self,
        notification: WindowNotification,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> fdo::Result<u32> {
        self.issue(
            notification,
            SenderWindowHint::Unhinted,
            connection,
            &header,
        )
        .await
    }

    async fn notify_titled_window(
        &self,
        notification: WindowNotification,
        window: TitledWindow,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> fdo::Result<u32> {
        let window_id_hint = SenderWindowHint::TitledWindow {
            app_id: window.app_id,
            title_part: window.title_part,
        };
        self.issue(notification, window_id_hint, connection, &header)
            .await
    }
}

#[cfg(test)]
mod tests {
    use maud::html;
    use sottomano_ctl::window_notifications::{NotificationSection, SectionStyle};

    use super::rendered_sections;
    use crate::desktop_notifications::notification_data::NotificationBody;

    #[test]
    fn sections_render_in_order_with_their_markup_and_escaped_text() {
        let sections = [
            NotificationSection {
                style: SectionStyle::Code,
                text: "cargo test <all>".to_owned(),
            },
            NotificationSection {
                style: SectionStyle::Quote,
                text: "Waiting for input".to_owned(),
            },
        ];
        assert_eq!(
            rendered_sections(&sections),
            NotificationBody::Text(
                html! {
                    pre { "cargo test <all>" }
                    "\n"
                    i { "Waiting for input" }
                }
                .into_string()
            )
        );
    }

    #[test]
    fn no_sections_make_a_bodiless_toast() {
        assert_eq!(rendered_sections(&[]), NotificationBody::Bodiless);
    }
}
