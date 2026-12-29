use chrono::{DateTime, Local};
use sottomano_bus_contract::{
    bus_contract::NOTIFICATION_QUIET_MODE_PATH,
    notification_quiet_mode::{QuietControlSource, QuietState},
};
use zbus::Connection;

use super::sottomano_bus_objects::NotificationQuietMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuietRequestEnd {
    NextScheduleEdge,
    At(DateTime<Local>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuietRequest {
    Set {
        state: QuietState,
        end: QuietRequestEnd,
    },
    FollowSchedule,
    Hold {
        holder: String,
    },
    HolderLeft(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuietStatusEnd {
    Unbounded,
    At(DateTime<Local>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuietStatus {
    pub state: QuietState,
    pub control: QuietControlSource,
    pub end: QuietStatusEnd,
}

impl Default for QuietStatus {
    fn default() -> Self {
        Self {
            state: QuietState::Audible,
            control: QuietControlSource::Schedule,
            end: QuietStatusEnd::Unbounded,
        }
    }
}

#[derive(Debug, Clone)]
pub struct QuietStatusPublisher {
    connection: Connection,
}

impl QuietStatusPublisher {
    pub(crate) fn new(connection: Connection) -> Self {
        Self { connection }
    }

    pub async fn publish(self, status: QuietStatus) -> zbus::Result<()> {
        let quiet_object = self
            .connection
            .object_server()
            .interface::<_, NotificationQuietMode>(NOTIFICATION_QUIET_MODE_PATH)
            .await?;
        let mut published = quiet_object.get_mut().await;
        if published.status == status {
            return Ok(());
        }
        published.status = status;
        let emitter = quiet_object.signal_emitter();
        published.quiet_state_changed(emitter).await?;
        published.control_source_changed(emitter).await?;
        published.ends_at_unix_seconds_changed(emitter).await
    }
}
