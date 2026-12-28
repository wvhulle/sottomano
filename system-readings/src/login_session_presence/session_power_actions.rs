use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SessionAction {
    Lock,
    LockAllSessions,
    ScreenOff,
    Sleep,
    Suspend,
    Hibernate,
    HybridSleep,
    SuspendThenHibernate,
    Reboot,
    RebootToFirmwareSetup,
    RebootToBootLoaderMenu,
    Halt,
    PowerOff,
    CancelScheduledShutdown,
    LogOut,
    TerminateSession,
    RestartShell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ActionFamily {
    Locking,
    Sleeping,
    Shutdown,
    Session,
}

impl ActionFamily {
    #[must_use]
    pub const fn actions(self) -> &'static [SessionAction] {
        match self {
            ActionFamily::Locking => &[
                SessionAction::Lock,
                SessionAction::LockAllSessions,
                SessionAction::ScreenOff,
            ],
            ActionFamily::Sleeping => &[
                SessionAction::Sleep,
                SessionAction::Suspend,
                SessionAction::Hibernate,
                SessionAction::HybridSleep,
                SessionAction::SuspendThenHibernate,
            ],
            ActionFamily::Shutdown => &[
                SessionAction::Reboot,
                SessionAction::RebootToFirmwareSetup,
                SessionAction::RebootToBootLoaderMenu,
                SessionAction::Halt,
                SessionAction::PowerOff,
                SessionAction::CancelScheduledShutdown,
            ],
            ActionFamily::Session => &[
                SessionAction::LogOut,
                SessionAction::TerminateSession,
                SessionAction::RestartShell,
            ],
        }
    }

    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            ActionFamily::Locking => "Lock",
            ActionFamily::Sleeping => "Sleep",
            ActionFamily::Shutdown => "Shut down",
            ActionFamily::Session => "Leave session",
        }
    }
}

impl SessionAction {
    #[must_use]
    pub fn mechanism(self) -> &'static str {
        match self {
            SessionAction::Lock => "logind LockSession",
            SessionAction::LockAllSessions => "logind LockSessions",
            SessionAction::ScreenOff => "compositor PowerOffMonitors",
            SessionAction::Sleep => "logind Sleep",
            SessionAction::Suspend => "logind Suspend",
            SessionAction::Hibernate => "logind Hibernate",
            SessionAction::HybridSleep => "logind HybridSleep",
            SessionAction::SuspendThenHibernate => "logind SuspendThenHibernate",
            SessionAction::Reboot => "logind Reboot",
            SessionAction::RebootToFirmwareSetup => "logind SetRebootToFirmwareSetup + Reboot",
            SessionAction::RebootToBootLoaderMenu => "logind SetRebootToBootLoaderMenu + Reboot",
            SessionAction::Halt => "logind Halt",
            SessionAction::PowerOff => "logind PowerOff",
            SessionAction::CancelScheduledShutdown => "logind CancelScheduledShutdown",
            SessionAction::LogOut => "compositor Quit",
            SessionAction::TerminateSession => "logind TerminateSession",
            SessionAction::RestartShell => "systemctl --user restart sottomano",
        }
    }
}

impl Display for SessionAction {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            SessionAction::Lock => "Lock",
            SessionAction::LockAllSessions => "Lock all sessions",
            SessionAction::ScreenOff => "Screen off",
            SessionAction::Sleep => "Sleep",
            SessionAction::Suspend => "Suspend",
            SessionAction::Hibernate => "Hibernate",
            SessionAction::HybridSleep => "Hybrid sleep",
            SessionAction::SuspendThenHibernate => "Suspend, then hibernate",
            SessionAction::Reboot => "Reboot",
            SessionAction::RebootToFirmwareSetup => "Reboot into firmware setup",
            SessionAction::RebootToBootLoaderMenu => "Reboot into boot menu",
            SessionAction::Halt => "Halt",
            SessionAction::PowerOff => "Power off",
            SessionAction::CancelScheduledShutdown => "Cancel scheduled shutdown",
            SessionAction::LogOut => "Log out",
            SessionAction::TerminateSession => "Terminate session",
            SessionAction::RestartShell => "Restart shell",
        })
    }
}
