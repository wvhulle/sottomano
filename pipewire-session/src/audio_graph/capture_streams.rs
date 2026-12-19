use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::SystemTime,
};

use super::{AppStream, AudioGraph, ProcessStream, StreamActivity, StreamFlow};
use crate::{
    DeviceDescription, Direction,
    object_props::{ApplicationName, GlobalId, ObjectSerial, ProcessId},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CapturedMedium {
    Camera,
    Microphone,
    Screen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppCapture {
    pub medium: CapturedMedium,
    pub source: DeviceDescription,
    pub since: SystemTime,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowCapture {
    pub application: ApplicationName,
    pub captures: Vec<AppCapture>,
}

struct ProcessCapture {
    process: ProcessId,
    application: ApplicationName,
    capture: AppCapture,
}

impl WindowCapture {
    fn add(&mut self, process_capture: ProcessCapture) {
        if let ApplicationName::Named(_) = process_capture.application {
            self.application = process_capture.application;
        }
        self.captures.push(process_capture.capture);
        self.captures.sort_by_key(|app_capture| app_capture.medium);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CameraDevice {
    Path(PathBuf),
    Unpathed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum VideoProducer {
    Camera(CameraDevice),
    Screen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VideoSourceNode {
    pub(crate) producer: VideoProducer,
    pub(crate) description: DeviceDescription,
}

pub(crate) struct MicrophoneRecording<'graph> {
    pub(crate) process: ProcessId,
    pub(crate) source_serial: ObjectSerial,
    pub(crate) stream: &'graph AppStream,
}

impl AudioGraph {
    fn linked_producer(&self, input_node: GlobalId) -> Option<GlobalId> {
        self.links
            .values()
            .find(|link_ends| link_ends.input_node == input_node)
            .map(|link_ends| link_ends.output_node)
    }

    fn stream_capture(&self, process_stream: &ProcessStream<'_>) -> Option<AppCapture> {
        let StreamActivity::Running { since } = process_stream.stream.stream_activity else {
            return None;
        };
        let producer = self.linked_producer(process_stream.id)?;
        match process_stream.stream.flow {
            StreamFlow::Playback => None,
            StreamFlow::AudioRecording => {
                let source_node = self.nodes.get(&producer)?;
                (source_node.direction == Direction::Input).then(|| AppCapture {
                    medium: CapturedMedium::Microphone,
                    source: source_node.description.clone(),
                    since,
                })
            }
            StreamFlow::VideoRecording => {
                let video_source = self.video_sources.get(&producer)?;
                Some(AppCapture {
                    medium: match video_source.producer {
                        VideoProducer::Camera(_) => CapturedMedium::Camera,
                        VideoProducer::Screen => CapturedMedium::Screen,
                    },
                    source: video_source.description.clone(),
                    since,
                })
            }
        }
    }

    fn process_capture_list(&self) -> impl Iterator<Item = ProcessCapture> {
        self.process_streams(StreamFlow::AudioRecording)
            .chain(self.process_streams(StreamFlow::VideoRecording))
            .filter_map(|process_stream| {
                Some(ProcessCapture {
                    capture: self.stream_capture(&process_stream)?,
                    application: self.stream_application(process_stream.stream),
                    process: process_stream.process,
                })
            })
    }

    #[must_use]
    pub fn capturing_processes(&self) -> BTreeMap<ProcessId, WindowCapture> {
        self.process_capture_list().fold(
            BTreeMap::<ProcessId, WindowCapture>::new(),
            |mut captures_by_process, process_capture| {
                let window_capture = captures_by_process
                    .entry(process_capture.process)
                    .or_default();
                window_capture.add(process_capture);
                captures_by_process
            },
        )
    }

    #[must_use]
    pub fn process_captures(&self, process: ProcessId) -> WindowCapture {
        self.process_capture_list()
            .filter(|process_capture| process_capture.process == process)
            .fold(
                WindowCapture::default(),
                |mut window_capture, process_capture| {
                    window_capture.add(process_capture);
                    window_capture
                },
            )
    }

    #[must_use]
    pub fn camera_description(&self, device: &Path) -> DeviceDescription {
        self.video_sources
            .values()
            .find(|video_source| {
                matches!(
                    &video_source.producer,
                    VideoProducer::Camera(CameraDevice::Path(path)) if path == device
                )
            })
            .map_or(DeviceDescription::Undescribed, |video_source| {
                video_source.description.clone()
            })
    }

    pub(crate) fn microphone_recordings(
        &self,
    ) -> impl Iterator<Item = (GlobalId, MicrophoneRecording<'_>)> {
        self.process_streams(StreamFlow::AudioRecording)
            .filter(|process_stream| {
                matches!(
                    process_stream.stream.stream_activity,
                    StreamActivity::Running { .. }
                )
            })
            .filter_map(|process_stream| {
                let source_node = self.nodes.get(&self.linked_producer(process_stream.id)?)?;
                (source_node.direction == Direction::Input).then_some((
                    process_stream.id,
                    MicrophoneRecording {
                        process: process_stream.process,
                        source_serial: source_node.serial,
                        stream: process_stream.stream,
                    },
                ))
            })
    }
}
