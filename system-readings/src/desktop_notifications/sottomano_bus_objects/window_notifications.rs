use std::{collections::HashMap, sync::Arc, time::Duration};

use sottomano_app_integration::program_icons::theme_icon_name;
use sottomano_bus_contract::{
    browser_page_reports::BrowserWindowId,
    bus_contract::ControlCallRefusal,
    window_notifications::{
        FocusedWindowPolicy, KeyedActionLabel, action_meanings::ActionMeaning, toast_hint_names,
    },
};
use sottomano_toml_config::{notification_categories::NotificationCategory, severity::Severity};
use tokio::sync::{OnceCell, mpsc};
use zbus::{Connection, OwnedVariant, fdo::DBusProxy, message::Header};

use crate::{
    desktop_notifications::{
        action_keyword_meanings::inferred_action_meaning,
        freedesktop_notification_server::{
            notification_hint_parsing::{hint_progress, parse_urgency},
            sender_process,
        },
        notification_data::{
            ExpireTimeout, IssuedNotificationIds, NotifAction, NotificationBody, NotificationData,
            NotificationId, NotificationProgress, NotificationReplacement, NotifyingAppName,
            ReplyPrompt, SenderBusBinding, SenderWindowHint, ServerEvent,
        },
        spec_hints::{
            IconReference, SoundRequest, SpecAppIcon, hint_str, notification_category,
            sound_request,
        },
        vendor_hints::{StackTag, stack_tag},
    },
    login_session_presence::sender_login_origin::LoginSessionLookup,
    system_protocol_clients::{
        dbus_desktop_buses::{OwnerProcess, prop},
        procfs_process_ancestry::process_ancestry,
    },
};

pub(crate) struct WindowNotifications {
    pub(crate) connection: Connection,
    pub(crate) issued_ids: Arc<IssuedNotificationIds>,
    pub(crate) events: mpsc::Sender<ServerEvent>,
    pub(crate) bus_proxy: Arc<OnceCell<DBusProxy<'static>>>,
    pub(crate) login_sessions: Arc<LoginSessionLookup>,
}

fn notification_body(body_markup: String) -> NotificationBody {
    if body_markup.is_empty() {
        NotificationBody::Bodiless
    } else {
        NotificationBody::Text(body_markup)
    }
}

struct ToastDetails {
    stated_meanings: HashMap<String, ActionMeaning>,
    severity: Severity,
    focused_window: FocusedWindowPolicy,
    window_id_hint: SenderWindowHint,
    stack_tag: StackTag,
    progress: NotificationProgress,
    reply: ReplyPrompt,
    sender_binding: SenderBusBinding,
    sound_request: SoundRequest,
    category: NotificationCategory,
    expire_timeout: ExpireTimeout,
    replacement: NotificationReplacement,
}

fn hinted_window(hints: &HashMap<String, OwnedVariant>) -> SenderWindowHint {
    if let Some(window_number) = prop::<i32>(hints, toast_hint_names::BROWSER_WINDOW) {
        return SenderWindowHint::BrowserWindow(BrowserWindowId::from(window_number));
    }
    let Some(app_id) = hint_str(hints, toast_hint_names::WINDOW_APP_ID) else {
        return SenderWindowHint::Unhinted;
    };
    let Some(title_part) = hint_str(hints, toast_hint_names::WINDOW_TITLE_PART) else {
        return SenderWindowHint::Unhinted;
    };
    SenderWindowHint::TitledWindow { app_id, title_part }
}

fn hinted_focused_window(hints: &HashMap<String, OwnedVariant>) -> FocusedWindowPolicy {
    match hint_str(hints, toast_hint_names::FOCUSED_WINDOW).as_deref() {
        None | Some("show") => FocusedWindowPolicy::Show,
        Some("skip") => FocusedWindowPolicy::Skip,
        Some(unknown_policy) => {
            tracing::warn!(policy = unknown_policy, "unknown focused-window hint");
            FocusedWindowPolicy::Show
        }
    }
}

fn stated_action_meanings(hints: &HashMap<String, OwnedVariant>) -> HashMap<String, ActionMeaning> {
    let Some(meanings_json) = hint_str(hints, toast_hint_names::ACTION_MEANINGS) else {
        return HashMap::new();
    };
    serde_json::from_str(&meanings_json).unwrap_or_else(|unreadable| {
        tracing::warn!(error = %unreadable, "unreadable action-meanings hint");
        HashMap::new()
    })
}

fn hinted_expire_timeout(hints: &HashMap<String, OwnedVariant>) -> ExpireTimeout {
    prop::<u32>(hints, toast_hint_names::EXPIRE_AFTER_MILLIS)
        .map_or(ExpireTimeout::ServerDefault, |millis| {
            ExpireTimeout::After(Duration::from_millis(u64::from(millis)))
        })
}

fn hinted_sender_binding(
    hints: &HashMap<String, OwnedVariant>,
    header: &Header<'_>,
) -> SenderBusBinding {
    if prop::<bool>(hints, toast_hint_names::CLOSES_WITH_SENDER) != Some(true) {
        return SenderBusBinding::Unbound;
    }
    let Some(sender) = header.sender() else {
        return SenderBusBinding::Unbound;
    };
    SenderBusBinding::ClosesWithSender(sender.to_string())
}

fn hinted_toast_details(
    hints: &HashMap<String, OwnedVariant>,
    header: &Header<'_>,
) -> ToastDetails {
    let reply = hint_str(hints, toast_hint_names::REPLY_PLACEHOLDER)
        .map_or(ReplyPrompt::NotOffered, |placeholder| {
            ReplyPrompt::Offered { placeholder }
        });
    ToastDetails {
        stated_meanings: stated_action_meanings(hints),
        severity: parse_urgency(hints),
        focused_window: hinted_focused_window(hints),
        window_id_hint: hinted_window(hints),
        stack_tag: stack_tag(hints),
        progress: hint_progress(hints),
        reply,
        sender_binding: hinted_sender_binding(hints, header),
        sound_request: sound_request(hints),
        category: notification_category(hints),
        expire_timeout: hinted_expire_timeout(hints),
        replacement: prop::<u32>(hints, toast_hint_names::REPLACES_TOAST).map_or(
            NotificationReplacement::Fresh,
            NotificationReplacement::from,
        ),
    }
}

struct SentNotification {
    program: String,
    summary: String,
    body: String,
    actions: Vec<KeyedActionLabel>,
}

impl WindowNotifications {
    async fn issue(
        &self,
        notification: SentNotification,
        details: ToastDetails,
        header: &Header<'_>,
    ) -> Result<NotificationId, ControlCallRefusal> {
        let sender = sender_process(&self.bus_proxy, &self.connection, header).await;
        let sender_login = self.login_sessions.sender_login_origin(sender).await;
        let id = self.issued_ids.replaced_or_fresh(details.replacement);
        tracing::debug!(
            ?id,
            program = %notification.program,
            replacement = ?details.replacement,
            window = ?details.window_id_hint,
            "toast issued"
        );
        let icon_name = theme_icon_name(&notification.program).unwrap_or(&notification.program);
        let data = NotificationData {
            app_name: NotifyingAppName::Named(notification.program.clone()),
            app_icon: SpecAppIcon::Given(IconReference::ThemeName(icon_name.to_owned())),
            summary: notification.summary,
            body: notification_body(notification.body),
            actions: notification
                .actions
                .into_iter()
                .map(|offered| NotifAction {
                    meaning: match details.stated_meanings.get(&offered.key) {
                        Some(stated_meaning) => *stated_meaning,
                        None => inferred_action_meaning(&offered.key, &offered.label),
                    },
                    key: offered.key,
                    label: offered.label,
                })
                .collect(),
            severity: details.severity,
            window_id_hint: details.window_id_hint,
            stack_tag: details.stack_tag,
            progress: details.progress,
            reply: details.reply,
            sender_binding: details.sender_binding,
            sound_request: details.sound_request,
            category: details.category,
            focused_window: details.focused_window,
            expire_timeout: details.expire_timeout,
            sender_ancestry: match sender {
                OwnerProcess::Identified(pid) => process_ancestry(pid),
                OwnerProcess::Unidentified => Vec::new(),
            },
            sender,
            sender_login,
            ..NotificationData::default()
        };
        self.events
            .send(ServerEvent::Notify {
                id,
                data: Box::new(data),
            })
            .await
            .map_err(|_| ControlCallRefusal::ShellStopped)?;
        Ok(id)
    }
}

#[zbus::interface(name = "work.sottomano.WindowNotifications1")]
impl WindowNotifications {
    async fn notify(
        &self,
        program: String,
        summary: String,
        body: String,
        actions: Vec<KeyedActionLabel>,
        hints: HashMap<String, OwnedVariant>,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<NotificationId, ControlCallRefusal> {
        let details = hinted_toast_details(&hints, &header);
        let notification = SentNotification {
            program,
            summary,
            body,
            actions,
        };
        self.issue(notification, details, &header).await
    }

    async fn close_tagged(&self, program: String, tag: String) -> Result<(), ControlCallRefusal> {
        self.events
            .send(ServerEvent::CloseTagged { program, tag })
            .await
            .map_err(|_| ControlCallRefusal::ShellStopped)
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::HashMap, time::Duration};

    use sottomano_bus_contract::window_notifications::toast_hint_names;
    use zbus::OwnedVariant;

    use super::{hinted_expire_timeout, notification_body};
    use crate::desktop_notifications::notification_data::{ExpireTimeout, NotificationBody};

    #[test]
    fn an_expiry_hint_sets_the_toast_lifetime() {
        let hints = HashMap::from([(
            toast_hint_names::EXPIRE_AFTER_MILLIS.to_owned(),
            OwnedVariant::from(5000_u32),
        )]);
        assert_eq!(
            hinted_expire_timeout(&hints),
            ExpireTimeout::After(Duration::from_secs(5))
        );
    }

    #[test]
    fn a_toast_without_expiry_hint_follows_the_severity_timeout() {
        assert_eq!(
            hinted_expire_timeout(&HashMap::new()),
            ExpireTimeout::ServerDefault
        );
    }

    #[test]
    fn an_empty_body_makes_a_bodiless_toast() {
        assert_eq!(notification_body(String::new()), NotificationBody::Bodiless);
    }

    #[test]
    fn body_markup_reaches_the_toast_unchanged() {
        assert_eq!(
            notification_body("<b>done</b>".to_owned()),
            NotificationBody::Text("<b>done</b>".to_owned())
        );
    }
}
