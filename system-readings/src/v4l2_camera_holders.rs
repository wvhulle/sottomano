use std::{
    collections::BTreeMap,
    io,
    path::PathBuf,
    time::{Duration, SystemTime},
};

use futures::{Stream, StreamExt, future::ready, stream};
use inotify::{Inotify, WatchMask};
use procfs::{
    ProcError,
    process::{FDInfo, FDTarget, Process, all_processes},
};
use sottomano_pipewire_session::{
    AppCapture, ApplicationName, AudioGraph, CapturedMedium, DaemonProcess, ProcessId,
    WindowCapture,
};

use crate::{
    ReadCadence, Source, SourcePresence,
    blocking_background_work::blocking,
    source_loops::{CarriedRead, ChangeTriggerStreams, RereadSchedule},
    system_protocol_clients::{
        procfs_process_scan::program_stem,
        udev_device_events::{device_events, subsystem_device_nodes},
    },
};

const VIDEO_SUBSYSTEM: &str = "video4linux";
const CAMERA_DEVICE_PREFIX: &str = "video";
const EVENT_BUFFER_BYTES: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraHold {
    pub process: ProcessId,
    pub device: PathBuf,
    pub program: ApplicationName,
    pub since: SystemTime,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CameraHolders {
    pub holds: Vec<CameraHold>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CameraWatchFailure {
    #[error("cannot watch camera devices: {0:?}")]
    Unwatchable(io::ErrorKind),
}

impl From<CameraWatchFailure> for SourcePresence {
    fn from(_failure: CameraWatchFailure) -> Self {
        SourcePresence::Present
    }
}

#[derive(Debug, Clone, Hash)]
pub struct CameraHoldersSource;

impl Source for CameraHoldersSource {
    type Value = CameraHolders;
    type SourceError = CameraWatchFailure;

    const NAME: &'static str = "Camera devices";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<CameraHolders, Self::SourceError>> + Send + 'static {
        let device_events = match armed_device_events() {
            Ok(device_events) => device_events.boxed(),
            Err(watch_failure) => {
                return stream::once(ready(Err(CameraWatchFailure::Unwatchable(
                    watch_failure.kind(),
                ))))
                .boxed()
                .fuse();
            }
        };
        device_events
            .map(Ok::<(), CameraWatchFailure>)
            .paced_rereads_carrying(
                Duration::ZERO,
                Vec::<CameraHold>::new(),
                |previous_holds| async move {
                    let scanned = blocking("camera holders scan", scanned_holds).await;
                    let holds = holds_since(&previous_holds, scanned, SystemTime::now());
                    CarriedRead {
                        carried_state: holds.clone(),
                        read_outcome: Ok(CameraHolders { holds }),
                    }
                },
                |_| RereadSchedule::WaitForTrigger,
            )
            .boxed()
            .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

fn holds_since(
    previous_holds: &[CameraHold],
    scanned: Vec<ScannedHold>,
    observed_at: SystemTime,
) -> Vec<CameraHold> {
    scanned
        .into_iter()
        .map(|scanned_hold| {
            let since = previous_holds
                .iter()
                .find(|previous| {
                    previous.process == scanned_hold.process
                        && previous.device == scanned_hold.device
                })
                .map_or(observed_at, |previous| previous.since);
            CameraHold {
                process: scanned_hold.process,
                device: scanned_hold.device,
                program: scanned_hold.program,
                since,
            }
        })
        .collect()
}

fn camera_devices() -> Vec<PathBuf> {
    match subsystem_device_nodes(VIDEO_SUBSYSTEM) {
        Ok(device_nodes) => device_nodes
            .into_iter()
            .filter(|device_node| {
                device_node
                    .file_name()
                    .and_then(|node_name| node_name.to_str())
                    .is_some_and(|node_name| node_name.starts_with(CAMERA_DEVICE_PREFIX))
            })
            .collect(),
        Err(error) => {
            tracing::warn!(error = %error, "camera: cannot enumerate video devices");
            Vec::new()
        }
    }
}

fn armed_device_events() -> io::Result<impl Stream<Item = ()> + Send + 'static> {
    let inotify = Inotify::init()?;
    let mut watches = inotify.watches();
    let held_events = WatchMask::OPEN | WatchMask::CLOSE_WRITE | WatchMask::CLOSE_NOWRITE;
    let mut watch_current_devices = move || {
        camera_devices().iter().for_each(|device| {
            watches
                .add(device, held_events)
                .inspect_err(|error| {
                    tracing::debug!(device = %device.display(), error = %error, "camera: device not watched");
                })
                .ok();
        });
    };
    watch_current_devices();
    let device_holds = inotify
        .into_event_stream([0u8; EVENT_BUFFER_BYTES])?
        .filter_map(|event| {
            ready(
                event
                    .inspect_err(
                        |error| tracing::warn!(error = %error, "camera: inotify read failed"),
                    )
                    .ok()
                    .map(drop),
            )
        });
    let device_arrivals = device_events(VIDEO_SUBSYSTEM).filter_map(move |device_event| {
        ready(match device_event {
            Ok(()) => {
                watch_current_devices();
                Some(())
            }
            Err(error) => {
                tracing::warn!(error = %error, "camera: device events stopped");
                None
            }
        })
    });
    Ok(stream::select(device_holds, device_arrivals))
}

struct ScannedHold {
    process: ProcessId,
    device: PathBuf,
    program: ApplicationName,
}

fn scanned_holds() -> Vec<ScannedHold> {
    let devices = camera_devices();
    if devices.is_empty() {
        return Vec::new();
    }
    let processes = match all_processes() {
        Ok(processes) => processes,
        Err(error) => {
            tracing::warn!(error = %error, "camera: cannot list processes");
            return Vec::new();
        }
    };
    processes
        .filter_map(|listed_process| {
            listed_process
                .inspect_err(|error| tracing::debug!(error = %error, "camera: unlistable process"))
                .ok()
        })
        .flat_map(|process| {
            let process_id = ProcessId::from(&process);
            let held = held_devices(&process, &devices);
            let program = match held.as_slice() {
                [] => ApplicationName::Unnamed,
                [_, ..] => match process.cmdline() {
                    Ok(arguments) => program_stem(&arguments)
                        .map_or(ApplicationName::Unnamed, |stem| {
                            ApplicationName::Named(stem.to_owned())
                        }),
                    Err(error) => {
                        tracing::debug!(process = process.pid, error = %error, "camera: no command line");
                        ApplicationName::Unnamed
                    }
                },
            };
            held.into_iter().map(move |device| ScannedHold {
                process: process_id,
                device,
                program: program.clone(),
            })
        })
        .collect()
}

fn held_devices(process: &Process, devices: &[PathBuf]) -> Vec<PathBuf> {
    let descriptors = match process.fd() {
        Ok(descriptors) => descriptors,
        Err(ProcError::PermissionDenied(_) | ProcError::NotFound(_)) => return Vec::new(),
        Err(error) => {
            tracing::debug!(process = process.pid, error = %error, "camera: descriptors unreadable");
            return Vec::new();
        }
    };
    let mut held: Vec<PathBuf> = descriptors
        .filter_map(|descriptor| match descriptor {
            Ok(FDInfo {
                target: FDTarget::Path(target),
                ..
            }) => Some(target),
            Ok(_) | Err(ProcError::NotFound(_)) => None,
            Err(error) => {
                tracing::debug!(error = %error, "camera: descriptor unreadable");
                None
            }
        })
        .filter(|target| devices.contains(target))
        .collect();
    held.sort();
    held.dedup();
    held
}

fn direct_camera_holds<'holders>(
    graph: &AudioGraph,
    holders: &'holders CameraHolders,
) -> Vec<&'holders CameraHold> {
    match graph.daemon_process {
        DaemonProcess::Known(daemon) => holders
            .holds
            .iter()
            .filter(|hold| hold.process != daemon)
            .collect(),
        DaemonProcess::Unknown => Vec::new(),
    }
}

fn camera_capture(graph: &AudioGraph, hold: &CameraHold) -> AppCapture {
    AppCapture {
        medium: CapturedMedium::Camera,
        source: graph.camera_description(&hold.device),
        since: hold.since,
    }
}

fn add_hold(window_capture: &mut WindowCapture, graph: &AudioGraph, hold: &CameraHold) {
    if let ApplicationName::Unnamed = window_capture.application {
        window_capture.application = hold.program.clone();
    }
    window_capture.captures.push(camera_capture(graph, hold));
    window_capture
        .captures
        .sort_by_key(|app_capture| app_capture.medium);
}

#[must_use]
pub fn capturing_processes(
    graph: &AudioGraph,
    holders: &CameraHolders,
) -> BTreeMap<ProcessId, WindowCapture> {
    direct_camera_holds(graph, holders).into_iter().fold(
        graph.capturing_processes(),
        |mut captures_by_process, hold| {
            add_hold(
                captures_by_process.entry(hold.process).or_default(),
                graph,
                hold,
            );
            captures_by_process
        },
    )
}

#[must_use]
pub fn process_captures(
    graph: &AudioGraph,
    holders: &CameraHolders,
    process: ProcessId,
) -> WindowCapture {
    direct_camera_holds(graph, holders)
        .into_iter()
        .filter(|hold| hold.process == process)
        .fold(
            graph.process_captures(process),
            |mut window_capture, hold| {
                add_hold(&mut window_capture, graph, hold);
                window_capture
            },
        )
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use sottomano_pipewire_session::{
        ApplicationName, AudioGraph, ProcessId, fixture_changes::daemon_known,
    };

    use super::{CameraHold, CameraHolders, ScannedHold, capturing_processes, holds_since};

    const PIPEWIRE_DAEMON: ProcessId = ProcessId::known(900);
    const CAMERA_APP: ProcessId = ProcessId::known(4100);

    fn held_by(process: ProcessId) -> CameraHold {
        CameraHold {
            process,
            device: "/dev/video0".into(),
            program: ApplicationName::Named("guvcview".to_owned()),
            since: SystemTime::UNIX_EPOCH,
        }
    }

    fn both_holding() -> CameraHolders {
        CameraHolders {
            holds: vec![held_by(PIPEWIRE_DAEMON), held_by(CAMERA_APP)],
        }
    }

    #[test]
    fn holds_wait_until_the_daemon_is_known() {
        let fresh_graph = AudioGraph::default();
        assert!(capturing_processes(&fresh_graph, &both_holding()).is_empty());
    }

    #[test]
    fn a_known_daemon_drops_only_its_own_hold() {
        let mut graph = AudioGraph::default();
        graph.apply(daemon_known(PIPEWIRE_DAEMON));
        let capturing: Vec<ProcessId> = capturing_processes(&graph, &both_holding())
            .into_keys()
            .collect();
        assert_eq!(capturing, vec![CAMERA_APP]);
    }

    fn scanned(process: ProcessId) -> ScannedHold {
        ScannedHold {
            process,
            device: "/dev/video0".into(),
            program: ApplicationName::Named("guvcview".to_owned()),
        }
    }

    #[test]
    fn a_continuing_hold_keeps_its_start_and_a_new_hold_starts_now() {
        let opened_at = SystemTime::UNIX_EPOCH + Duration::from_secs(100);
        let rescanned_at = opened_at + Duration::from_secs(60);
        let first = holds_since(&[], vec![scanned(ProcessId::known(7))], opened_at);
        let second = holds_since(
            &first,
            vec![scanned(ProcessId::known(7)), scanned(ProcessId::known(8))],
            rescanned_at,
        );

        let start_of = |holds: &[CameraHold], process: ProcessId| {
            holds
                .iter()
                .find(|hold| hold.process == process)
                .map(|hold| hold.since)
        };
        assert_eq!(start_of(&second, ProcessId::known(7)), Some(opened_at));
        assert_eq!(start_of(&second, ProcessId::known(8)), Some(rescanned_at));
    }
}
