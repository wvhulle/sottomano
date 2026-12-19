use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use zbus::{Signature, zvariant::Type};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NotificationId(u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("0 is not a notification id")]
pub struct NotANotificationId;

impl TryFrom<u32> for NotificationId {
    type Error = NotANotificationId;

    fn try_from(issued_id: u32) -> Result<Self, NotANotificationId> {
        match issued_id {
            0 => Err(NotANotificationId),
            issued_id => Ok(NotificationId(issued_id)),
        }
    }
}

impl From<NotificationId> for u32 {
    fn from(notification: NotificationId) -> Self {
        notification.0
    }
}

impl NotificationId {
    #[must_use]
    pub const fn first() -> Self {
        NotificationId(1)
    }

    #[must_use]
    pub const fn known(issued_id: u32) -> Self {
        assert!(issued_id != 0, "a known notification id is positive");
        NotificationId(issued_id)
    }
}

impl fmt::Display for NotificationId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

impl Serialize for NotificationId {
    fn serialize<Wire: Serializer>(&self, serializer: Wire) -> Result<Wire::Ok, Wire::Error> {
        serializer.serialize_u32(self.0)
    }
}

impl<'de> Deserialize<'de> for NotificationId {
    fn deserialize<Wire: Deserializer<'de>>(deserializer: Wire) -> Result<Self, Wire::Error> {
        NotificationId::try_from(u32::deserialize(deserializer)?).map_err(de::Error::custom)
    }
}

impl Type for NotificationId {
    const SIGNATURE: &'static Signature = &Signature::U32;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseReason {
    Expired,
    Dismissed,
    ClosedByCall,
    Undefined,
}

impl From<CloseReason> for u32 {
    fn from(reason: CloseReason) -> Self {
        match reason {
            CloseReason::Expired => 1,
            CloseReason::Dismissed => 2,
            CloseReason::ClosedByCall => 3,
            CloseReason::Undefined => 4,
        }
    }
}

impl Serialize for CloseReason {
    fn serialize<Wire: Serializer>(&self, serializer: Wire) -> Result<Wire::Ok, Wire::Error> {
        serializer.serialize_u32(u32::from(*self))
    }
}

impl<'de> Deserialize<'de> for CloseReason {
    fn deserialize<Wire: Deserializer<'de>>(deserializer: Wire) -> Result<Self, Wire::Error> {
        Ok(match u32::deserialize(deserializer)? {
            1 => CloseReason::Expired,
            2 => CloseReason::Dismissed,
            3 => CloseReason::ClosedByCall,
            _ => CloseReason::Undefined,
        })
    }
}

impl Type for CloseReason {
    const SIGNATURE: &'static Signature = &Signature::U32;
}
