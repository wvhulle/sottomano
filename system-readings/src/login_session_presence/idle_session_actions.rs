use crate::login_session_presence::session_power_actions::SessionAction;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IdleAction {
    Lock,
    ScreenOff,
    Sleep,
    Hibernate,
    PowerOff,
}

impl IdleAction {
    pub const ALL: [IdleAction; 5] = [
        Self::Lock,
        Self::ScreenOff,
        Self::Sleep,
        Self::Hibernate,
        Self::PowerOff,
    ];

    #[must_use]
    pub const fn stored_name(self) -> &'static str {
        match self {
            IdleAction::Lock => "lock_user",
            IdleAction::ScreenOff => "screen_off",
            IdleAction::Sleep => "sleep",
            IdleAction::Hibernate => "hibernate",
            IdleAction::PowerOff => "power_down",
        }
    }

    #[must_use]
    pub fn session_action(self) -> SessionAction {
        match self {
            IdleAction::Lock => SessionAction::Lock,
            IdleAction::ScreenOff => SessionAction::ScreenOff,
            IdleAction::Sleep => SessionAction::Sleep,
            IdleAction::Hibernate => SessionAction::Hibernate,
            IdleAction::PowerOff => SessionAction::PowerOff,
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("stored idle action {stored_name:?} is unknown")]
pub struct UnknownIdleAction {
    pub stored_name: String,
}

impl TryFrom<&str> for IdleAction {
    type Error = UnknownIdleAction;

    fn try_from(stored_name: &str) -> Result<Self, Self::Error> {
        match stored_name {
            "lock_user" => Ok(IdleAction::Lock),
            "screen_off" => Ok(IdleAction::ScreenOff),
            "sleep" => Ok(IdleAction::Sleep),
            "hibernate" => Ok(IdleAction::Hibernate),
            "power_down" => Ok(IdleAction::PowerOff),
            _ => Err(UnknownIdleAction {
                stored_name: stored_name.to_owned(),
            }),
        }
    }
}
