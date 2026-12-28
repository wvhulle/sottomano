use serde::{Deserialize, Serialize};

use super::{IndicatorPath, PlacedChild};
use crate::{
    indicator_keys::{
        child_identity::ChildIdentity, ci_run_indicators::CiRunKey,
        claude_usage_indicators::ClaudeUsageKey, copilot_usage_indicators::CopilotUsageKey,
        journal_indicators::JournalIndicatorKey, llama_server_indicators::LlamaServerKey,
        message_bus_indicators::MessageBusKey, openrouter_credit_indicators::OpenRouterCreditKey,
        pending_upgrade_indicators::PendingUpgradeKey,
        protection_indicators::ProtectionIndicatorKey, systemd_indicators::SystemdIndicatorKey,
    },
    menu_handles::menu_group_keys::ServicesGroupKey,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ServicesIndicatorPath {
    LlamaServer(LlamaServerKey),
    CiRuns(CiRunKey),
    ClaudeUsage(ClaudeUsageKey),
    CopilotUsage(CopilotUsageKey),
    OpenRouterCredit(OpenRouterCreditKey),
    SystemdManager(SystemdIndicatorKey),
    SystemJournal(JournalIndicatorKey),
    UserJournal(JournalIndicatorKey),
    ClamavProtection(ProtectionIndicatorKey),
    PendingUpgrades(PendingUpgradeKey),
    MessageBuses(MessageBusKey),
}

impl From<&ServicesIndicatorPath> for ServicesGroupKey {
    fn from(path: &ServicesIndicatorPath) -> Self {
        match path {
            ServicesIndicatorPath::LlamaServer(_) => ServicesGroupKey::LlamaServer,
            ServicesIndicatorPath::CiRuns(_) => ServicesGroupKey::CiRuns,
            ServicesIndicatorPath::ClaudeUsage(_) => ServicesGroupKey::ClaudeUsage,
            ServicesIndicatorPath::CopilotUsage(_) => ServicesGroupKey::CopilotUsage,
            ServicesIndicatorPath::OpenRouterCredit(_) => ServicesGroupKey::OpenRouterCredit,
            ServicesIndicatorPath::SystemdManager(_) => ServicesGroupKey::SystemdManager,
            ServicesIndicatorPath::SystemJournal(_) => ServicesGroupKey::SystemJournal,
            ServicesIndicatorPath::UserJournal(_) => ServicesGroupKey::UserJournal,
            ServicesIndicatorPath::ClamavProtection(_) => ServicesGroupKey::ClamavProtection,
            ServicesIndicatorPath::PendingUpgrades(_) => ServicesGroupKey::PendingUpgrades,
            ServicesIndicatorPath::MessageBuses(_) => ServicesGroupKey::MessageBuses,
        }
    }
}

impl<'path> From<&'path ServicesIndicatorPath> for &'path dyn ChildIdentity {
    fn from(path: &'path ServicesIndicatorPath) -> Self {
        match path {
            ServicesIndicatorPath::LlamaServer(child) => child,
            ServicesIndicatorPath::CiRuns(child) => child,
            ServicesIndicatorPath::ClaudeUsage(child) => child,
            ServicesIndicatorPath::CopilotUsage(child) => child,
            ServicesIndicatorPath::OpenRouterCredit(child) => child,
            ServicesIndicatorPath::SystemdManager(child) => child,
            ServicesIndicatorPath::SystemJournal(child)
            | ServicesIndicatorPath::UserJournal(child) => child,
            ServicesIndicatorPath::ClamavProtection(child) => child,
            ServicesIndicatorPath::PendingUpgrades(child) => child,
            ServicesIndicatorPath::MessageBuses(child) => child,
        }
    }
}

impl From<PlacedChild<ServicesGroupKey, LlamaServerKey>> for IndicatorPath {
    fn from(placed: PlacedChild<ServicesGroupKey, LlamaServerKey>) -> Self {
        IndicatorPath::Services(ServicesIndicatorPath::LlamaServer(placed.child))
    }
}

impl From<PlacedChild<ServicesGroupKey, CiRunKey>> for IndicatorPath {
    fn from(placed: PlacedChild<ServicesGroupKey, CiRunKey>) -> Self {
        IndicatorPath::Services(ServicesIndicatorPath::CiRuns(placed.child))
    }
}

impl From<PlacedChild<ServicesGroupKey, ClaudeUsageKey>> for IndicatorPath {
    fn from(placed: PlacedChild<ServicesGroupKey, ClaudeUsageKey>) -> Self {
        IndicatorPath::Services(ServicesIndicatorPath::ClaudeUsage(placed.child))
    }
}

impl From<PlacedChild<ServicesGroupKey, CopilotUsageKey>> for IndicatorPath {
    fn from(placed: PlacedChild<ServicesGroupKey, CopilotUsageKey>) -> Self {
        IndicatorPath::Services(ServicesIndicatorPath::CopilotUsage(placed.child))
    }
}

impl From<PlacedChild<ServicesGroupKey, OpenRouterCreditKey>> for IndicatorPath {
    fn from(placed: PlacedChild<ServicesGroupKey, OpenRouterCreditKey>) -> Self {
        IndicatorPath::Services(ServicesIndicatorPath::OpenRouterCredit(placed.child))
    }
}

impl From<PlacedChild<ServicesGroupKey, SystemdIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<ServicesGroupKey, SystemdIndicatorKey>) -> Self {
        IndicatorPath::Services(ServicesIndicatorPath::SystemdManager(placed.child))
    }
}

impl From<PlacedChild<ServicesGroupKey, JournalIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<ServicesGroupKey, JournalIndicatorKey>) -> Self {
        IndicatorPath::Services(match placed.group {
            ServicesGroupKey::SystemJournal => ServicesIndicatorPath::SystemJournal(placed.child),
            ServicesGroupKey::UserJournal => ServicesIndicatorPath::UserJournal(placed.child),
            ServicesGroupKey::LlamaServer
            | ServicesGroupKey::CiRuns
            | ServicesGroupKey::ClaudeUsage
            | ServicesGroupKey::CopilotUsage
            | ServicesGroupKey::OpenRouterCredit
            | ServicesGroupKey::SystemdManager
            | ServicesGroupKey::ClamavProtection
            | ServicesGroupKey::PendingUpgrades
            | ServicesGroupKey::MessageBuses => {
                unreachable!("these indicators belong to another group")
            }
        })
    }
}

impl From<PlacedChild<ServicesGroupKey, ProtectionIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<ServicesGroupKey, ProtectionIndicatorKey>) -> Self {
        IndicatorPath::Services(ServicesIndicatorPath::ClamavProtection(placed.child))
    }
}

impl From<PlacedChild<ServicesGroupKey, PendingUpgradeKey>> for IndicatorPath {
    fn from(placed: PlacedChild<ServicesGroupKey, PendingUpgradeKey>) -> Self {
        IndicatorPath::Services(ServicesIndicatorPath::PendingUpgrades(placed.child))
    }
}

impl From<PlacedChild<ServicesGroupKey, MessageBusKey>> for IndicatorPath {
    fn from(placed: PlacedChild<ServicesGroupKey, MessageBusKey>) -> Self {
        IndicatorPath::Services(ServicesIndicatorPath::MessageBuses(placed.child))
    }
}
