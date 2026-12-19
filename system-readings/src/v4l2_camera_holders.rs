use std::{
    collections::BTreeMap,
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use futures::{Stream, StreamExt, future::ready, stream};
use inotify::{EventMask, Inotify, WatchMask};
use sottomano_pipewire_session::{
    AppCapture, ApplicationName, AudioGraph, CapturedMedium, ProcessId, WindowCapture,
};

use crate::{
    PushedSource, Source, SourcePresence,
    blocking_background_work::blocking,
    source_loops::{CarriedRead, ChangeTriggerStreams, RereadSchedule},
    system_protocol_clients::procfs_process_scan::program_stem,
};

const DEVICE_DIRECTORY: &str = "/dev";
const PROCESS_DIRECTORY: &str = "/proc";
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

impl Source for CameraHolders {
    type SourceError = CameraWatchFailure;
    type SourceInputs = ();

    const NAME: &'static str = "Camera devices";
}

impl PushedSource for CameraHolders {
    fn pushed_values(
        (): Self::SourceInputs,
    ) -> impl Stream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        let device_events = match armed_device_events() {
            Ok(device_events) => device_events.boxed(),
            Err(watch_failure) => {
                return stream::once(ready(Err(CameraWatchFailure::Unwatchable(
                    watch_failure.kind(),
                ))))
                .boxed();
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

fn is_camera_device(name: &OsStr) -> bool {
    name.to_str()
        .is_some_and(|name| name.starts_with(CAMERA_DEVICE_PREFIX))
}

fn camera_devices() -> Vec<PathBuf> {
    match fs::read_dir(DEVICE_DIRECTORY) {
        Ok(entries) => entries
            .filter_map(|entry| {
                entry
                    .inspect_err(
                        |error| tracing::debug!(error = %error, "camera: unreadable /dev entry"),
                    )
                    .ok()
            })
            .filter(|entry| is_camera_device(&entry.file_name()))
            .map(|entry| entry.path())
            .collect(),
        Err(error) => {
            tracing::warn!(error = %error, "camera: cannot list /dev");
            Vec::new()
        }
    }
}

fn armed_device_events() -> io::Result<impl Stream<Item = ()> + Send + 'static> {
    let inotify = Inotify::init()?;
    let mut watches = inotify.watches();
    let device_directory = watches.add(DEVICE_DIRECTORY, WatchMask::CREATE | WatchMask::DELETE)?;
    let held_events = WatchMask::OPEN | WatchMask::CLOSE_WRITE | WatchMask::CLOSE_NOWRITE;
    camera_devices().iter().for_each(|device| {
        watches
            .add(device, held_events)
            .inspect_err(|error| {
                tracing::debug!(device = %device.display(), error = %error, "camera: device not watched");
            })
            .ok();
    });
    Ok(inotify
        .into_event_stream([0u8; EVENT_BUFFER_BYTES])?
        .filter_map(move |event| {
            let event = match event {
                Ok(event) => event,
                Err(error) => {
                    tracing::warn!(error = %error, "camera: inotify read failed");
                    return ready(None);
                }
            };
            if event.wd != device_directory {
                return ready(Some(()));
            }
            let Some(name) = event.name.filter(|name| is_camera_device(name)) else {
                return ready(None);
            };
            if event.mask.contains(EventMask::CREATE) {
                let device = Path::new(DEVICE_DIRECTORY).join(&name);
                watches
                    .add(&device, held_events)
                    .inspect_err(|error| {
                        tracing::debug!(device = %device.display(), error = %error, "camera: new device not watched");
                    })
                    .ok();
            }
            ready(Some(()))
        }))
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
    let processes = match fs::read_dir(PROCESS_DIRECTORY) {
        Ok(processes) => processes,
        Err(error) => {
            tracing::warn!(error = %error, "camera: cannot list /proc");
            return Vec::new();
        }
    };
    processes
        .filter_map(|entry| {
            entry
                .inspect_err(
                    |error| tracing::debug!(error = %error, "camera: unreadable /proc entry"),
                )
                .ok()
        })
        .filter_map(|entry| process_of_entry(&entry.file_name()))
        .flat_map(|process| {
            held_devices(process, &devices)
                .into_iter()
                .map(move |device| ScannedHold {
                    process,
                    device,
                    program: process_program(process),
                })
        })
        .collect()
}

fn held_devices(process: ProcessId, devices: &[PathBuf]) -> Vec<PathBuf> {
    let descriptor_directory = Path::new(PROCESS_DIRECTORY)
        .join(process.to_string())
        .join("fd");
    let descriptors = match fs::read_dir(&descriptor_directory) {
        Ok(descriptors) => descriptors,
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::PermissionDenied | io::ErrorKind::NotFound
            ) =>
        {
            return Vec::new();
        }
        Err(error) => {
            tracing::debug!(process = %process, error = %error, "camera: descriptors unreadable");
            return Vec::new();
        }
    };
    let mut held: Vec<PathBuf> = descriptors
        .filter_map(descriptor_target)
        .filter(|target| devices.contains(target))
        .collect();
    held.sort();
    held.dedup();
    held
}

fn process_of_entry(name: &OsStr) -> Option<ProcessId> {
    let name = name.to_str()?;
    if !name.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    name.parse::<ProcessId>()
        .inspect_err(|error| tracing::debug!(name, error = %error, "camera: pid out of range"))
        .ok()
}

fn descriptor_target(descriptor: io::Result<fs::DirEntry>) -> Option<PathBuf> {
    let read_target = descriptor.and_then(|descriptor| fs::read_link(descriptor.path()));
    match read_target {
        Ok(target) => Some(target),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => {
            tracing::debug!(error = %error, "camera: descriptor unreadable");
            None
        }
    }
}

fn process_program(process: ProcessId) -> ApplicationName {
    let command_line_path = Path::new(PROCESS_DIRECTORY)
        .join(process.to_string())
        .join("cmdline");
    let Some(command_line) = fs::read(&command_line_path)
        .inspect_err(
            |error| tracing::debug!(process = %process, error = %error, "camera: no command line"),
        )
        .ok()
    else {
        return ApplicationName::Unnamed;
    };
    let arguments: Vec<String> = command_line
        .split(|byte| *byte == 0)
        .filter(|argument| !argument.is_empty())
        .filter_map(|argument| {
            String::from_utf8(argument.to_vec())
                .inspect_err(
                    |error| tracing::debug!(error = %error, "camera: argument is not UTF-8"),
                )
                .ok()
        })
        .collect();
    program_stem(&arguments).map_or(ApplicationName::Unnamed, |stem| {
        ApplicationName::Named(stem.to_owned())
    })
}

fn direct_camera_holds<'holders>(
    graph: &AudioGraph,
    holders: &'holders CameraHolders,
) -> impl Iterator<Item = &'holders CameraHold> {
    let daemon = graph.pipewire_daemon();
    holders
        .holds
        .iter()
        .filter(move |hold| Some(hold.process) != daemon)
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
    direct_camera_holds(graph, holders).fold(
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

    use sottomano_pipewire_session::{ApplicationName, ProcessId};

    use super::{CameraHold, ScannedHold, holds_since};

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
