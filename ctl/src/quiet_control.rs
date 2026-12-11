use serde::{Deserialize, Serialize};
use zbus::zvariant::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[zvariant(signature = "s")]
#[serde(rename_all = "kebab-case")]
pub enum QuietState {
    Quiet,
    Audible,
}

impl QuietState {
    #[must_use]
    pub const fn wire_name(self) -> &'static str {
        match self {
            QuietState::Quiet => "quiet",
            QuietState::Audible => "audible",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuietControlSource {
    Schedule,
    Manual,
    Held,
}

impl QuietControlSource {
    #[must_use]
    pub const fn wire_name(self) -> &'static str {
        match self {
            QuietControlSource::Schedule => "schedule",
            QuietControlSource::Manual => "manual",
            QuietControlSource::Held => "held",
        }
    }
}

#[zbus::proxy(
    interface = "work.sottomano.Quiet1",
    default_service = "work.sottomano",
    default_path = "/work/sottomano/Quiet1"
)]
pub trait QuietControl {
    fn set_until_schedule_edge(&self, state: QuietState) -> zbus::Result<()>;

    fn set_until(&self, state: QuietState, until_unix_seconds: i64) -> zbus::Result<()>;

    fn follow_schedule(&self) -> zbus::Result<()>;

    fn hold(&self) -> zbus::Result<()>;

    #[zbus(property)]
    fn state(&self) -> zbus::Result<String>;

    #[zbus(property)]
    fn control(&self) -> zbus::Result<String>;

    #[zbus(property)]
    fn ends_at(&self) -> zbus::Result<String>;
}
