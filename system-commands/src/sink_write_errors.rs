use std::{io, path::PathBuf};

use rustix::io::Errno;
use sottomano_compositor_model::compositor_requests::CompositorRequestFailure;
use sottomano_system_readings::system_protocol_clients::{http_json_client, shell_command_output};
use tokio::task::JoinError;
#[cfg(feature = "libvirt-domains")]
use virt::error::Error as VirtError;

#[derive(Debug, Clone, thiserror::Error)]
pub enum BusWriteError {
    #[error("{0} is not reachable")]
    ServiceUnreachable(&'static str),
    #[error("D-Bus call failed: {0}")]
    Call(#[from] zbus::Error),
    #[error("the service refused the change")]
    Refused,
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum GuestPowerError {
    #[error(transparent)]
    Command(#[from] shell_command_output::Error),
    #[error("{target}: {source}")]
    Http {
        target: String,
        source: http_json_client::Error,
    },
    #[error("no process {0}")]
    NoSuchProcess(i32),
    #[error("signalling process {runtime_pid}: {errno}")]
    Signal { runtime_pid: i32, errno: Errno },
    #[error("{0} has no power button this shell can press")]
    NoPowerButton(&'static str),
    #[error("QMP monitor {}: {failure_kind}", socket_path.display())]
    Monitor {
        socket_path: PathBuf,
        failure_kind: io::ErrorKind,
    },
    #[cfg(feature = "libvirt-domains")]
    #[error("libvirt: {0}")]
    Libvirt(#[from] VirtError),
    #[error("{group_name} cannot start {request} from the bar")]
    StartUnsupported {
        group_name: &'static str,
        request: String,
    },
    #[error("sottomano was built without the libvirt-domains feature")]
    LibvirtNotBuilt,
    #[error("the power change task {0}")]
    WorkerStopped(WorkerEnding),
    #[error("{}", .0.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "))]
    SeveralRefused(Vec<GuestPowerError>),
}

impl From<JoinError> for GuestPowerError {
    fn from(join_error: JoinError) -> Self {
        GuestPowerError::WorkerStopped(WorkerEnding::from(join_error))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WorkerEnding {
    #[error("panicked")]
    Panicked,
    #[error("was cancelled")]
    Cancelled,
}

impl From<JoinError> for WorkerEnding {
    fn from(join_error: JoinError) -> Self {
        if join_error.is_panic() {
            WorkerEnding::Panicked
        } else {
            WorkerEnding::Cancelled
        }
    }
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum SessionActionError {
    #[error(transparent)]
    Compositor(#[from] CompositorRequestFailure),
    #[error(transparent)]
    Command(#[from] shell_command_output::Error),
    #[error("logind: {0}")]
    Logind(#[from] BusWriteError),
}
