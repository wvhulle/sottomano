use sottomano_ctl::system_ids::ProcessId;
use tokio::sync::OnceCell;
use zbus::proxy::CacheProperties;

use crate::{
    login_session_presence::{logind_manager::ManagerProxy, logind_session_facts::SessionProxy},
    system_protocol_clients::dbus_desktop_buses::OwnerProcess,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SenderLoginOrigin {
    #[default]
    LocalLogin,
    RemoteLogin,
}

#[derive(Default)]
pub struct LoginSessionLookup {
    system_bus: OnceCell<zbus::Connection>,
}

impl LoginSessionLookup {
    pub async fn sender_login_origin(&self, sender: OwnerProcess) -> SenderLoginOrigin {
        let OwnerProcess::Identified(sender_pid) = sender else {
            return SenderLoginOrigin::LocalLogin;
        };
        match self.session_origin(sender_pid).await {
            Ok(origin) => origin,
            Err(lookup_failure) => {
                tracing::debug!(%sender_pid, error = %lookup_failure, "process: no login session");
                SenderLoginOrigin::LocalLogin
            }
        }
    }

    async fn session_origin(&self, sender_pid: ProcessId) -> zbus::Result<SenderLoginOrigin> {
        let system_bus = self
            .system_bus
            .get_or_try_init(zbus::Connection::system)
            .await?;
        let manager = ManagerProxy::builder(system_bus)
            .cache_properties(CacheProperties::No)
            .build()
            .await?;
        let session_path = manager.get_session_by_pid(u32::from(sender_pid)).await?;
        let session = SessionProxy::builder(system_bus)
            .cache_properties(CacheProperties::No)
            .path(session_path)
            .build()
            .await?;
        Ok(if session.remote().await? {
            SenderLoginOrigin::RemoteLogin
        } else {
            SenderLoginOrigin::LocalLogin
        })
    }
}
