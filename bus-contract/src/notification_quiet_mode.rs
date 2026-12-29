use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};
use zbus::Type;

use crate::bus_contract::ControlCallRefusal;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[zbus(signature = "s")]
pub enum QuietState {
    Quiet,
    Audible,
}

impl Display for QuietState {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            QuietState::Quiet => "quiet",
            QuietState::Audible => "audible",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[zbus(signature = "s")]
pub enum QuietControlSource {
    Schedule,
    Manual,
    Held,
}

impl Display for QuietControlSource {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            QuietControlSource::Schedule => "schedule",
            QuietControlSource::Manual => "manual",
            QuietControlSource::Held => "held",
        })
    }
}

pub const UNBOUNDED_END: i64 = 0;

#[zbus::proxy(
    interface = "work.sottomano.NotificationQuietMode1",
    default_service = "work.sottomano",
    default_path = "/work/sottomano/NotificationQuietMode"
)]
pub trait NotificationQuietMode1 {
    fn set_until_schedule_edge(&self, state: QuietState) -> Result<(), ControlCallRefusal>;

    fn set_until(
        &self,
        state: QuietState,
        until_unix_seconds: i64,
    ) -> Result<(), ControlCallRefusal>;

    fn follow_schedule(&self) -> Result<(), ControlCallRefusal>;

    fn hold(&self) -> Result<(), ControlCallRefusal>;

    #[zbus(property)]
    fn quiet_state(&self) -> zbus::Result<QuietState>;

    #[zbus(property)]
    fn control_source(&self) -> zbus::Result<QuietControlSource>;

    #[zbus(property)]
    fn ends_at_unix_seconds(&self) -> zbus::Result<i64>;
}
