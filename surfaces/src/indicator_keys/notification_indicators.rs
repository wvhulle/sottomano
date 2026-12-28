use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum NotificationIndicatorKey {
    PendingNotifications,
    DoNotDisturb,
    NotificationSound,
}

impl Display for NotificationIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            NotificationIndicatorKey::PendingNotifications => "Pending notifications",
            NotificationIndicatorKey::DoNotDisturb => "Do not disturb",
            NotificationIndicatorKey::NotificationSound => "Notification sound",
        })
    }
}
