use std::env;

use futures::{StreamExt, future, stream};
use zbus::proxy::CacheProperties;
use zbus_systemd::login1::ManagerProxy;

use super::session_power_actions::SessionAction;
use crate::system_protocol_clients::dbus_desktop_buses::SystemBus;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Allowed {
    pub action: SessionAction,
    pub authorisation: ActionAuthorisation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionAuthorisation {
    Unchallenged,
    AfterChallenge,
}

const LOGIND_CAPABILITY_QUERIES_IN_FLIGHT: usize = 4;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Permissions {
    pub allowed: Vec<Allowed>,
}

enum Answer {
    Granted,
    AfterChallenge,
    Denied,
}

impl Answer {
    fn always() -> Self {
        Answer::Granted
    }
}

impl From<&zbus::Result<String>> for Answer {
    fn from(reply: &zbus::Result<String>) -> Self {
        match reply.as_deref() {
            Ok("yes") => Answer::Granted,
            Ok("challenge") => Answer::AfterChallenge,
            Ok(_) => Answer::Denied,
            Err(e) => {
                tracing::debug!(error = %e, "logind capability query");
                Answer::Denied
            }
        }
    }
}

async fn answer_for(proxy: &ManagerProxy<'static>, action: SessionAction) -> Answer {
    match action {
        SessionAction::Lock
        | SessionAction::LockAllSessions
        | SessionAction::ScreenOff
        | SessionAction::LogOut
        | SessionAction::TerminateSession => Answer::always(),
        SessionAction::Sleep => Answer::from(&proxy.can_sleep().await),
        SessionAction::Suspend => Answer::from(&proxy.can_suspend().await),
        SessionAction::Hibernate => Answer::from(&proxy.can_hibernate().await),
        SessionAction::HybridSleep => Answer::from(&proxy.can_hybrid_sleep().await),
        SessionAction::SuspendThenHibernate => {
            Answer::from(&proxy.can_suspend_then_hibernate().await)
        }
        SessionAction::Reboot => Answer::from(&proxy.can_reboot().await),
        SessionAction::RebootToFirmwareSetup => {
            Answer::from(&proxy.can_reboot_to_firmware_setup().await)
        }
        SessionAction::RebootToBootLoaderMenu => {
            Answer::from(&proxy.can_reboot_to_boot_loader_menu().await)
        }
        SessionAction::Halt => Answer::from(&proxy.can_halt().await),
        SessionAction::PowerOff => Answer::from(&proxy.can_power_off().await),
        SessionAction::CancelScheduledShutdown => match proxy.scheduled_shutdown().await {
            Ok((kind, _)) if !kind.is_empty() => Answer::Granted,
            Ok(_) | Err(_) => Answer::Denied,
        },
        SessionAction::RestartShell => match env::var_os("INVOCATION_ID") {
            Some(_) => Answer::Granted,
            None => Answer::Denied,
        },
    }
}

async fn allowed(proxy: &ManagerProxy<'static>, action: SessionAction) -> Option<Allowed> {
    match answer_for(proxy, action).await {
        Answer::Granted => Some(Allowed {
            action,
            authorisation: ActionAuthorisation::Unchallenged,
        }),
        Answer::AfterChallenge => Some(Allowed {
            action,
            authorisation: ActionAuthorisation::AfterChallenge,
        }),
        Answer::Denied => None,
    }
}

pub async fn read(system_bus: SystemBus, shown_actions: Vec<SessionAction>) -> Permissions {
    let Ok(proxy) = ManagerProxy::builder(&system_bus.connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await
    else {
        return Permissions::default();
    };
    Permissions {
        allowed: stream::iter(shown_actions)
            .map(|action| allowed(&proxy, action))
            .buffered(LOGIND_CAPABILITY_QUERIES_IN_FLIGHT)
            .filter_map(future::ready)
            .collect()
            .await,
    }
}
