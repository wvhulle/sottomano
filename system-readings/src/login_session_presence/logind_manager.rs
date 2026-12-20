use std::env;

use futures::{Stream, StreamExt, TryFutureExt, future::ready, stream};
use futures_rx::RxExt;
use sottomano_system_ids::ProcessId;
use zbus::proxy::CacheProperties;
use zbus_systemd::login1::ManagerProxy;

use crate::system_protocol_clients::dbus_desktop_buses::SystemBus;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InhibitorProcess {
    Running(ProcessId),
    Unnumbered,
}

#[derive(Debug)]
pub struct InhibitorRow {
    pub what: String,
    pub who: String,
    pub why: String,
    pub mode: String,
    pub holder_process: InhibitorProcess,
}

impl From<(String, String, String, String, u32, u32)> for InhibitorRow {
    fn from(
        (what, who, why, mode, _uid, raw_pid): (String, String, String, String, u32, u32),
    ) -> Self {
        InhibitorRow {
            holder_process: match raw_pid {
                0 => InhibitorProcess::Unnumbered,
                raw_pid => InhibitorProcess::Running(
                    ProcessId::try_from(raw_pid).expect("logind reports kernel process ids"),
                ),
            },
            what,
            who,
            why,
            mode,
        }
    }
}

#[must_use]
pub fn session_id() -> String {
    env::var("XDG_SESSION_ID").unwrap_or_else(|_| "auto".to_owned())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SleepEdge {
    Suspending,
    Resumed,
}

pub fn sleep_edges(system_bus: &SystemBus) -> impl Stream<Item = SleepEdge> + Send + use<> {
    sleep_signals(system_bus.connection.clone())
        .try_flatten_stream()
        .filter_map(|edge| {
            ready(
                edge.inspect_err(|sleep_failure| {
                    tracing::warn!(error = %sleep_failure, "logind sleep signal");
                })
                .ok(),
            )
        })
        .distinct_until_changed()
}

pub fn resumes(system_bus: &SystemBus) -> impl Stream<Item = ()> + Send + use<> {
    sleep_edges(system_bus).filter_map(|edge| ready((edge == SleepEdge::Resumed).then_some(())))
}

async fn sleep_signals(
    system: zbus::Connection,
) -> zbus::Result<impl Stream<Item = zbus::Result<SleepEdge>> + Send> {
    let manager = ManagerProxy::builder(&system)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    let signalled_edges = manager.receive_prepare_for_sleep().await?.map(|signal| {
        Ok(if *signal.args()?.start() {
            SleepEdge::Suspending
        } else {
            SleepEdge::Resumed
        })
    });
    let edge_at_subscribe = if manager.preparing_for_sleep().await? {
        SleepEdge::Suspending
    } else {
        SleepEdge::Resumed
    };
    Ok(stream::iter([Ok(edge_at_subscribe)]).chain(signalled_edges))
}
