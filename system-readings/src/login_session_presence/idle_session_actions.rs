use std::{
    array,
    ops::{Index, IndexMut},
};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IdleStages<Value> {
    pub lock: Value,
    pub screen_off: Value,
    pub sleep: Value,
    pub hibernate: Value,
    pub power_off: Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StagedValue<Value> {
    pub stage: IdleAction,
    pub value: Value,
}

impl<Value> IdleStages<Value> {
    pub fn per_stage(mut value_for: impl FnMut(IdleAction) -> Value) -> Self {
        IdleStages {
            lock: value_for(IdleAction::Lock),
            screen_off: value_for(IdleAction::ScreenOff),
            sleep: value_for(IdleAction::Sleep),
            hibernate: value_for(IdleAction::Hibernate),
            power_off: value_for(IdleAction::PowerOff),
        }
    }

    pub fn map<Mapped>(
        self,
        mut mapping: impl FnMut(IdleAction, Value) -> Mapped,
    ) -> IdleStages<Mapped> {
        let IdleStages {
            lock,
            screen_off,
            sleep,
            hibernate,
            power_off,
        } = self;
        IdleStages {
            lock: mapping(IdleAction::Lock, lock),
            screen_off: mapping(IdleAction::ScreenOff, screen_off),
            sleep: mapping(IdleAction::Sleep, sleep),
            hibernate: mapping(IdleAction::Hibernate, hibernate),
            power_off: mapping(IdleAction::PowerOff, power_off),
        }
    }

    #[must_use]
    pub const fn as_ref(&self) -> IdleStages<&Value> {
        IdleStages {
            lock: &self.lock,
            screen_off: &self.screen_off,
            sleep: &self.sleep,
            hibernate: &self.hibernate,
            power_off: &self.power_off,
        }
    }

    pub const fn as_mut(&mut self) -> IdleStages<&mut Value> {
        IdleStages {
            lock: &mut self.lock,
            screen_off: &mut self.screen_off,
            sleep: &mut self.sleep,
            hibernate: &mut self.hibernate,
            power_off: &mut self.power_off,
        }
    }

    pub fn iter(&self) -> array::IntoIter<StagedValue<&Value>, 5> {
        self.as_ref().into_iter()
    }

    pub fn iter_mut(&mut self) -> array::IntoIter<StagedValue<&mut Value>, 5> {
        self.as_mut().into_iter()
    }
}

impl<Value> IntoIterator for IdleStages<Value> {
    type Item = StagedValue<Value>;
    type IntoIter = array::IntoIter<StagedValue<Value>, 5>;

    fn into_iter(self) -> Self::IntoIter {
        let IdleStages {
            lock,
            screen_off,
            sleep,
            hibernate,
            power_off,
        } = self;
        [
            StagedValue {
                stage: IdleAction::Lock,
                value: lock,
            },
            StagedValue {
                stage: IdleAction::ScreenOff,
                value: screen_off,
            },
            StagedValue {
                stage: IdleAction::Sleep,
                value: sleep,
            },
            StagedValue {
                stage: IdleAction::Hibernate,
                value: hibernate,
            },
            StagedValue {
                stage: IdleAction::PowerOff,
                value: power_off,
            },
        ]
        .into_iter()
    }
}

impl<'table, Value> IntoIterator for &'table IdleStages<Value> {
    type Item = StagedValue<&'table Value>;
    type IntoIter = array::IntoIter<StagedValue<&'table Value>, 5>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'table, Value> IntoIterator for &'table mut IdleStages<Value> {
    type Item = StagedValue<&'table mut Value>;
    type IntoIter = array::IntoIter<StagedValue<&'table mut Value>, 5>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl<Value> Index<IdleAction> for IdleStages<Value> {
    type Output = Value;

    fn index(&self, stage: IdleAction) -> &Value {
        match stage {
            IdleAction::Lock => &self.lock,
            IdleAction::ScreenOff => &self.screen_off,
            IdleAction::Sleep => &self.sleep,
            IdleAction::Hibernate => &self.hibernate,
            IdleAction::PowerOff => &self.power_off,
        }
    }
}

impl<Value> IndexMut<IdleAction> for IdleStages<Value> {
    fn index_mut(&mut self, stage: IdleAction) -> &mut Value {
        match stage {
            IdleAction::Lock => &mut self.lock,
            IdleAction::ScreenOff => &mut self.screen_off,
            IdleAction::Sleep => &mut self.sleep,
            IdleAction::Hibernate => &mut self.hibernate,
            IdleAction::PowerOff => &mut self.power_off,
        }
    }
}
