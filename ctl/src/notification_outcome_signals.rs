use crate::notification_ids::{CloseReason, NotificationId};

#[zbus::proxy(
    interface = "org.freedesktop.Notifications",
    default_service = "org.freedesktop.Notifications",
    default_path = "/org/freedesktop/Notifications"
)]
pub trait NotificationOutcomes {
    #[zbus(signal)]
    fn action_invoked(&self, id: NotificationId, action_key: String) -> zbus::Result<()>;

    #[zbus(signal)]
    fn notification_closed(&self, id: NotificationId, reason: CloseReason) -> zbus::Result<()>;

    #[zbus(signal)]
    fn notification_replied(&self, id: NotificationId, text: String) -> zbus::Result<()>;
}
