use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};
use sottomano_system_readings::login_session_presence::idle_session_actions::IdleAction;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum IdlePauseIndicatorKey {
    Timeline,
    Lock,
    ScreenOff,
    StandbyOnMains,
    Standby,
    Hibernate,
    SystemHibernateDelay,
    HibernateDelayFailure,
    PowerDown,
    ScheduledShutdown,
}

impl IdlePauseIndicatorKey {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            IdlePauseIndicatorKey::Timeline => "Timeline",
            IdlePauseIndicatorKey::Lock => "Lock",
            IdlePauseIndicatorKey::ScreenOff => "Screen off",
            IdlePauseIndicatorKey::StandbyOnMains => "Standby on mains",
            IdlePauseIndicatorKey::Standby => "Standby",
            IdlePauseIndicatorKey::Hibernate => "Hibernate",
            IdlePauseIndicatorKey::SystemHibernateDelay => "System hibernate delay",
            IdlePauseIndicatorKey::HibernateDelayFailure => "Hibernate delay not changed",
            IdlePauseIndicatorKey::PowerDown => "Power-down",
            IdlePauseIndicatorKey::ScheduledShutdown => "Shutdown scheduled",
        }
    }
}

impl From<IdleAction> for IdlePauseIndicatorKey {
    fn from(stage: IdleAction) -> Self {
        match stage {
            IdleAction::Lock => IdlePauseIndicatorKey::Lock,
            IdleAction::ScreenOff => IdlePauseIndicatorKey::ScreenOff,
            IdleAction::Sleep => IdlePauseIndicatorKey::Standby,
            IdleAction::Hibernate => IdlePauseIndicatorKey::Hibernate,
            IdleAction::PowerOff => IdlePauseIndicatorKey::PowerDown,
        }
    }
}

impl Display for IdlePauseIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(self.title())
    }
}
