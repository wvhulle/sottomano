use chrono::{DateTime, Local};
use sottomano_bus_contract::{
    bus_contract::COLOR_SCHEME_SWITCH_PATH,
    color_scheme_switch::{AutoSwitchState, ColorScheme},
};
use zbus::Connection;

use super::sottomano_bus_objects::ColorSchemeSwitch;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppearanceRequest {
    SetScheme(ColorScheme),
    ToggleScheme,
    AutoSwitch(AutoSwitchState),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchemeReading {
    Unread,
    Read(ColorScheme),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NextSchemeSwitch {
    Unscheduled,
    At(DateTime<Local>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppearanceStatus {
    pub scheme: SchemeReading,
    pub auto_switch: AutoSwitchState,
    pub next_switch: NextSchemeSwitch,
}

impl Default for AppearanceStatus {
    fn default() -> Self {
        Self {
            scheme: SchemeReading::Unread,
            auto_switch: AutoSwitchState::Off,
            next_switch: NextSchemeSwitch::Unscheduled,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppearanceStatusPublisher {
    connection: Connection,
}

impl AppearanceStatusPublisher {
    pub(crate) fn new(connection: Connection) -> Self {
        Self { connection }
    }

    pub async fn publish(self, status: AppearanceStatus) -> zbus::Result<()> {
        let appearance_object = self
            .connection
            .object_server()
            .interface::<_, ColorSchemeSwitch>(COLOR_SCHEME_SWITCH_PATH)
            .await?;
        let mut published = appearance_object.get_mut().await;
        if published.status == status {
            return Ok(());
        }
        published.status = status;
        let emitter = appearance_object.signal_emitter();
        published.scheme_changed(emitter).await?;
        published.auto_switch_changed(emitter).await?;
        published.next_switch_at_unix_seconds_changed(emitter).await
    }
}
