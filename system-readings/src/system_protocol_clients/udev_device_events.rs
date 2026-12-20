use std::{
    io,
    os::fd::{AsFd, OwnedFd},
    path::{Path, PathBuf},
};

use futures::{Stream, TryFutureExt, stream};
use tokio::io::{Interest, unix::AsyncFd};
use udev::{Enumerator, MonitorBuilder, MonitorSocket};

use crate::source_loops::ChangeWatchFailure;

struct DeviceEventMonitor {
    socket: MonitorSocket,
    readiness: AsyncFd<OwnedFd>,
}

pub fn device_events(
    subsystem: &'static str,
) -> impl Stream<Item = Result<(), ChangeWatchFailure>> + Send {
    async move {
        let socket = MonitorBuilder::new()?
            .match_subsystem(subsystem)?
            .listen()?;
        let socket_descriptor = socket.as_fd().try_clone_to_owned()?;
        let readiness =
            unsafe { AsyncFd::register_with_interest(socket_descriptor, Interest::READABLE) }
                .map_err(io::Error::from)?;
        Ok::<_, io::Error>(stream::unfold(
            DeviceEventMonitor { socket, readiness },
            drained_events,
        ))
    }
    .map_err(ChangeWatchFailure::from)
    .try_flatten_stream()
}

async fn drained_events(
    monitor: DeviceEventMonitor,
) -> Option<(Result<(), ChangeWatchFailure>, DeviceEventMonitor)> {
    let drained = match monitor.readiness.readable().await {
        Ok(mut ready_guard) => {
            monitor.socket.iter().for_each(drop);
            ready_guard.clear_ready();
            Ok(())
        }
        Err(readiness_failure) => Err(ChangeWatchFailure::from(readiness_failure)),
    };
    Some((drained, monitor))
}

pub fn subsystem_device_paths(subsystem: &str) -> io::Result<Vec<PathBuf>> {
    let mut enumerator = Enumerator::new()?;
    enumerator.match_subsystem(subsystem)?;
    let mut device_paths: Vec<PathBuf> = enumerator
        .scan_devices()?
        .map(|device| device.syspath().to_path_buf())
        .collect();
    device_paths.sort();
    Ok(device_paths)
}

pub fn subsystem_device_nodes(subsystem: &str) -> io::Result<Vec<PathBuf>> {
    let mut enumerator = Enumerator::new()?;
    enumerator.match_subsystem(subsystem)?;
    let mut device_nodes: Vec<PathBuf> = enumerator
        .scan_devices()?
        .filter_map(|device| device.devnode().map(Path::to_path_buf))
        .collect();
    device_nodes.sort();
    Ok(device_nodes)
}
