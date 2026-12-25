use sottomano_compositor_model::compositor_requests::CompositorRequest;
use sottomano_system_readings::{
    login_session_presence::{logind_manager, session_power_actions::SessionAction},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use zbus::{Connection, proxy::CacheProperties};
use zbus_systemd::{login1::ManagerProxy, systemd1};

use crate::sink_write_errors::{BusWriteError, SessionActionError};

const SHELL_UNIT: &str = "sottomano.service";
const BOOT_LOADER_MENU_DEFAULT_TIMEOUT: u64 = 0;

pub enum SessionActionRoute {
    Compositor(CompositorRequest),
    ShellRestart,
    SystemServices(SystemServiceAction),
}

#[derive(Debug, Clone, Copy)]
pub struct SystemServiceAction {
    session_action: SessionAction,
}

#[must_use]
pub fn routed_session_action(session_action: SessionAction) -> SessionActionRoute {
    match session_action {
        SessionAction::ScreenOff => {
            SessionActionRoute::Compositor(CompositorRequest::PowerOffMonitors)
        }
        SessionAction::LogOut => SessionActionRoute::Compositor(CompositorRequest::Quit),
        SessionAction::RestartShell => SessionActionRoute::ShellRestart,
        service_action => SessionActionRoute::SystemServices(SystemServiceAction {
            session_action: service_action,
        }),
    }
}

pub async fn restart_shell() -> Result<(), SessionActionError> {
    restart_shell_unit().await.map_err(BusWriteError::from)?;
    Ok(())
}

async fn restart_shell_unit() -> zbus::Result<()> {
    let session_bus = Connection::session().await?;
    systemd1::ManagerProxy::builder(&session_bus)
        .cache_properties(CacheProperties::No)
        .build()
        .await?
        .restart_unit(SHELL_UNIT.to_owned(), "replace".to_owned())
        .await?;
    Ok(())
}

impl SystemServiceAction {
    pub async fn perform(self, system_bus: SystemBus) -> Result<(), SessionActionError> {
        perform_logind_action(&system_bus, self.session_action)
            .await
            .map_err(BusWriteError::from)?;
        Ok(())
    }
}

async fn perform_logind_action(
    system_bus: &SystemBus,
    session_action: SessionAction,
) -> zbus::Result<()> {
    let manager = ManagerProxy::builder(&system_bus.connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    match session_action {
        SessionAction::ScreenOff | SessionAction::LogOut | SessionAction::RestartShell => Ok(()),
        SessionAction::Lock => manager.lock_session(logind_manager::session_id()).await,
        SessionAction::LockAllSessions => manager.lock_sessions().await,
        SessionAction::Sleep => manager.sleep(0).await,
        SessionAction::Suspend => manager.suspend(true).await,
        SessionAction::Hibernate => manager.hibernate(true).await,
        SessionAction::HybridSleep => manager.hybrid_sleep(true).await,
        SessionAction::SuspendThenHibernate => manager.suspend_then_hibernate(true).await,
        SessionAction::Reboot => manager.reboot(true).await,
        SessionAction::RebootToFirmwareSetup => {
            manager.set_reboot_to_firmware_setup(true).await?;
            manager.reboot(true).await
        }
        SessionAction::RebootToBootLoaderMenu => {
            manager
                .set_reboot_to_boot_loader_menu(BOOT_LOADER_MENU_DEFAULT_TIMEOUT)
                .await?;
            manager.reboot(true).await
        }
        SessionAction::Halt => manager.halt(true).await,
        SessionAction::PowerOff => manager.power_off(true).await,
        SessionAction::CancelScheduledShutdown => {
            manager.cancel_scheduled_shutdown().await.map(drop)
        }
        SessionAction::TerminateSession => {
            manager
                .terminate_session(logind_manager::session_id())
                .await
        }
    }
}
