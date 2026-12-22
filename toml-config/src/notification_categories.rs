use std::{fmt, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

const VENDOR_PREFIX: &str = "x-";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum NotificationCategory {
    Call,
    CallEnded,
    CallIncoming,
    CallUnanswered,
    Device,
    DeviceAdded,
    DeviceError,
    DeviceRemoved,
    Email,
    EmailArrived,
    EmailBounced,
    InstantMessage,
    InstantMessageError,
    InstantMessageReceived,
    Network,
    NetworkConnected,
    NetworkDisconnected,
    NetworkError,
    Presence,
    PresenceOffline,
    PresenceOnline,
    Transfer,
    TransferComplete,
    TransferError,
    AgentApproval,
    AgentWaiting,
    AgentFinished,
    AgentFailed,
    AgentPlan,
    CiPassed,
    CiFailed,
    AuthFailed,
    Vendor(String),
    #[default]
    Unspecified,
}

struct NamedCategory {
    category_name: &'static str,
    category: NotificationCategory,
}

const NAMED_CATEGORIES: [NamedCategory; 32] = [
    NamedCategory {
        category_name: "call",
        category: NotificationCategory::Call,
    },
    NamedCategory {
        category_name: "call.ended",
        category: NotificationCategory::CallEnded,
    },
    NamedCategory {
        category_name: "call.incoming",
        category: NotificationCategory::CallIncoming,
    },
    NamedCategory {
        category_name: "call.unanswered",
        category: NotificationCategory::CallUnanswered,
    },
    NamedCategory {
        category_name: "device",
        category: NotificationCategory::Device,
    },
    NamedCategory {
        category_name: "device.added",
        category: NotificationCategory::DeviceAdded,
    },
    NamedCategory {
        category_name: "device.error",
        category: NotificationCategory::DeviceError,
    },
    NamedCategory {
        category_name: "device.removed",
        category: NotificationCategory::DeviceRemoved,
    },
    NamedCategory {
        category_name: "email",
        category: NotificationCategory::Email,
    },
    NamedCategory {
        category_name: "email.arrived",
        category: NotificationCategory::EmailArrived,
    },
    NamedCategory {
        category_name: "email.bounced",
        category: NotificationCategory::EmailBounced,
    },
    NamedCategory {
        category_name: "im",
        category: NotificationCategory::InstantMessage,
    },
    NamedCategory {
        category_name: "im.error",
        category: NotificationCategory::InstantMessageError,
    },
    NamedCategory {
        category_name: "im.received",
        category: NotificationCategory::InstantMessageReceived,
    },
    NamedCategory {
        category_name: "network",
        category: NotificationCategory::Network,
    },
    NamedCategory {
        category_name: "network.connected",
        category: NotificationCategory::NetworkConnected,
    },
    NamedCategory {
        category_name: "network.disconnected",
        category: NotificationCategory::NetworkDisconnected,
    },
    NamedCategory {
        category_name: "network.error",
        category: NotificationCategory::NetworkError,
    },
    NamedCategory {
        category_name: "presence",
        category: NotificationCategory::Presence,
    },
    NamedCategory {
        category_name: "presence.offline",
        category: NotificationCategory::PresenceOffline,
    },
    NamedCategory {
        category_name: "presence.online",
        category: NotificationCategory::PresenceOnline,
    },
    NamedCategory {
        category_name: "transfer",
        category: NotificationCategory::Transfer,
    },
    NamedCategory {
        category_name: "transfer.complete",
        category: NotificationCategory::TransferComplete,
    },
    NamedCategory {
        category_name: "transfer.error",
        category: NotificationCategory::TransferError,
    },
    NamedCategory {
        category_name: "x-agent.approval",
        category: NotificationCategory::AgentApproval,
    },
    NamedCategory {
        category_name: "x-agent.waiting",
        category: NotificationCategory::AgentWaiting,
    },
    NamedCategory {
        category_name: "x-agent.finished",
        category: NotificationCategory::AgentFinished,
    },
    NamedCategory {
        category_name: "x-agent.failed",
        category: NotificationCategory::AgentFailed,
    },
    NamedCategory {
        category_name: "x-agent.plan",
        category: NotificationCategory::AgentPlan,
    },
    NamedCategory {
        category_name: "x-ci.passed",
        category: NotificationCategory::CiPassed,
    },
    NamedCategory {
        category_name: "x-ci.failed",
        category: NotificationCategory::CiFailed,
    },
    NamedCategory {
        category_name: "x-auth.failed",
        category: NotificationCategory::AuthFailed,
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownCategory {
    category_name: String,
}

impl fmt::Display for UnknownCategory {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "unknown notification category {:?}: use a freedesktop category such as \
             transfer.complete, one of sottomano's x-agent.*, x-ci.* or x-auth.* categories, or \
             another vendor category starting with x-",
            self.category_name
        )
    }
}

fn named_category(category_name: &str) -> Option<NotificationCategory> {
    NAMED_CATEGORIES
        .iter()
        .find(|named| named.category_name == category_name)
        .map(|named| named.category.clone())
}

impl NotificationCategory {
    #[must_use]
    pub fn hinted(category_name: &str) -> Self {
        named_category(category_name)
            .unwrap_or_else(|| NotificationCategory::Vendor(category_name.to_owned()))
    }

    pub fn all_named() -> impl Iterator<Item = NotificationCategory> {
        NAMED_CATEGORIES.into_iter().map(|named| named.category)
    }
}

impl FromStr for NotificationCategory {
    type Err = UnknownCategory;

    fn from_str(category_name: &str) -> Result<Self, Self::Err> {
        if let Some(category) = named_category(category_name) {
            return Ok(category);
        }
        if category_name.starts_with(VENDOR_PREFIX) && category_name.len() > VENDOR_PREFIX.len() {
            return Ok(NotificationCategory::Vendor(category_name.to_owned()));
        }
        Err(UnknownCategory {
            category_name: category_name.to_owned(),
        })
    }
}

impl fmt::Display for NotificationCategory {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NotificationCategory::Vendor(vendor_name) => formatter.write_str(vendor_name),
            NotificationCategory::Unspecified => formatter.write_str("unspecified"),
            named_variant => NAMED_CATEGORIES
                .iter()
                .find(|named| named.category == *named_variant)
                .map_or(Ok(()), |named| formatter.write_str(named.category_name)),
        }
    }
}

pub struct CategoryEvent<'category>(&'category NotificationCategory);

impl<'category> From<&'category NotificationCategory> for CategoryEvent<'category> {
    fn from(category: &'category NotificationCategory) -> Self {
        CategoryEvent(category)
    }
}

impl fmt::Display for CategoryEvent<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let event_name = match self.0 {
            NotificationCategory::Call => "Call",
            NotificationCategory::CallEnded => "Call ended",
            NotificationCategory::CallIncoming => "Incoming call",
            NotificationCategory::CallUnanswered => "Unanswered call",
            NotificationCategory::Device => "Device",
            NotificationCategory::DeviceAdded => "Device added",
            NotificationCategory::DeviceError => "Device error",
            NotificationCategory::DeviceRemoved => "Device removed",
            NotificationCategory::Email => "Email",
            NotificationCategory::EmailArrived => "Email arrived",
            NotificationCategory::EmailBounced => "Email bounced",
            NotificationCategory::InstantMessage => "Instant message",
            NotificationCategory::InstantMessageError => "Message error",
            NotificationCategory::InstantMessageReceived => "Message received",
            NotificationCategory::Network => "Network",
            NotificationCategory::NetworkConnected => "Network connected",
            NotificationCategory::NetworkDisconnected => "Network disconnected",
            NotificationCategory::NetworkError => "Network error",
            NotificationCategory::Presence => "Presence",
            NotificationCategory::PresenceOffline => "Went offline",
            NotificationCategory::PresenceOnline => "Came online",
            NotificationCategory::Transfer => "Transfer",
            NotificationCategory::TransferComplete => "Transfer complete",
            NotificationCategory::TransferError => "Transfer failed",
            NotificationCategory::AgentApproval => "Agent needs approval",
            NotificationCategory::AgentWaiting => "Agent waiting",
            NotificationCategory::AgentFinished => "Agent finished",
            NotificationCategory::AgentFailed => "Agent failed",
            NotificationCategory::AgentPlan => "Agent plan ready",
            NotificationCategory::CiPassed => "CI passed",
            NotificationCategory::CiFailed => "CI failed",
            NotificationCategory::AuthFailed => "Authentication failed",
            NotificationCategory::Vendor(vendor_name) => vendor_name,
            NotificationCategory::Unspecified => "Unspecified",
        };
        formatter.write_str(event_name)
    }
}

impl Serialize for NotificationCategory {
    fn serialize<Output: Serializer>(
        &self,
        serializer: Output,
    ) -> Result<Output::Ok, Output::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for NotificationCategory {
    fn deserialize<Input: Deserializer<'de>>(deserializer: Input) -> Result<Self, Input::Error> {
        let category_name = String::deserialize(deserializer)?;
        category_name.parse().map_err(de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::NotificationCategory;

    #[test]
    fn a_config_category_must_be_known_or_a_vendor_name() {
        assert_eq!(
            "x-agent.finished".parse::<NotificationCategory>(),
            Ok(NotificationCategory::AgentFinished)
        );
        assert_eq!(
            "x-gnome.music".parse::<NotificationCategory>(),
            Ok(NotificationCategory::Vendor("x-gnome.music".to_owned()))
        );
        assert!("agent.finished".parse::<NotificationCategory>().is_err());
    }
}
