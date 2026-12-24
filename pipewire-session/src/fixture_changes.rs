use std::time::SystemTime;

use crate::{
    DeviceFlow, OutputKind,
    audio_graph::{
        AppStream, AudioNode, Change, DefaultNodeChange, GraphChange, KindHint, Levels, LinkEnds,
        NodeDevice, NodePlacement, StreamActivity, StreamFlow, StreamOwner, VideoProducer,
        VideoSourceNode,
    },
    channel_values::{DeviceDescription, MuteState},
    level_resolution::cubic,
    object_props::{ApplicationName, GlobalId, ObjectSerial, ProcessId},
    peak_meters::PeakLevel,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixtureChannel {
    Speaker,
    Microphone,
}

impl From<FixtureChannel> for DeviceFlow {
    fn from(fixture_channel: FixtureChannel) -> Self {
        match fixture_channel {
            FixtureChannel::Speaker => DeviceFlow::Output,
            FixtureChannel::Microphone => DeviceFlow::Input,
        }
    }
}

pub struct FixtureDevice<'fixture> {
    pub channel: FixtureChannel,
    pub node: GlobalId,
    pub serial: ObjectSerial,
    pub description: &'fixture str,
    pub percent: i64,
    pub output_kind: OutputKind,
}

#[must_use]
pub fn default_device(fixture_device: &FixtureDevice<'_>) -> Vec<GraphChange> {
    let direction = DeviceFlow::from(fixture_device.channel);
    let name = format!("fixture.{}", direction.label());
    let node = AudioNode {
        direction,
        name: name.clone(),
        description: DeviceDescription::Described(fixture_device.description.to_owned()),
        device: NodeDevice::Deviceless,
        props_kind: KindHint::Hinted(fixture_device.output_kind),
        serial: fixture_device.serial,
        placement: NodePlacement::Unrouted,
        levels: Levels {
            channel_volumes: vec![cubic(fixture_device.percent); 2],
            mute_state: MuteState::Audible,
        },
    };
    vec![
        GraphChange::from(Change::NodeAdded {
            id: fixture_device.node,
            node,
        }),
        GraphChange::from(Change::DefaultChanged(DefaultNodeChange::Named {
            direction,
            name,
        })),
    ]
}

#[must_use]
pub fn daemon_known(daemon: ProcessId) -> GraphChange {
    GraphChange::from(Change::DaemonKnown(daemon))
}

#[must_use]
pub fn measured_peaks(output_level: f32, input_level: f32) -> Vec<GraphChange> {
    vec![
        GraphChange::from(Change::PeakMeasured(PeakLevel {
            direction: DeviceFlow::Output,
            level: output_level,
        })),
        GraphChange::from(Change::PeakMeasured(PeakLevel {
            direction: DeviceFlow::Input,
            level: input_level,
        })),
    ]
}

pub enum FixtureCaptureSource<'fixture> {
    Microphone {
        source_node: GlobalId,
    },
    Screen {
        producer_node: GlobalId,
        producer_description: &'fixture str,
    },
}

pub struct FixtureCapture<'fixture> {
    pub process: ProcessId,
    pub application: &'fixture str,
    pub stream_node: GlobalId,
    pub stream_serial: ObjectSerial,
    pub link: GlobalId,
    pub source: FixtureCaptureSource<'fixture>,
    pub since: SystemTime,
}

#[must_use]
pub fn running_capture(fixture_capture: &FixtureCapture<'_>) -> Vec<GraphChange> {
    let stream_id = fixture_capture.stream_node;
    let producer = match &fixture_capture.source {
        FixtureCaptureSource::Microphone { source_node } => *source_node,
        FixtureCaptureSource::Screen { producer_node, .. } => *producer_node,
    };
    let flow = match &fixture_capture.source {
        FixtureCaptureSource::Microphone { .. } => StreamFlow::AudioRecording,
        FixtureCaptureSource::Screen { .. } => StreamFlow::VideoRecording,
    };
    let producer_change = match &fixture_capture.source {
        FixtureCaptureSource::Microphone { .. } => None,
        FixtureCaptureSource::Screen {
            producer_node,
            producer_description,
        } => Some(Change::VideoSourceAdded {
            id: *producer_node,
            video_source: VideoSourceNode {
                producer: VideoProducer::Screen,
                description: DeviceDescription::Described((*producer_description).to_owned()),
            },
        }),
    };
    producer_change
        .into_iter()
        .chain([
            Change::StreamAdded {
                id: stream_id,
                stream: AppStream {
                    owner: StreamOwner::Process(fixture_capture.process),
                    serial: fixture_capture.stream_serial,
                    flow,
                    application: ApplicationName::Named(fixture_capture.application.to_owned()),
                    stream_activity: StreamActivity::Idle,
                    levels: Levels::default(),
                },
            },
            Change::LinkAdded {
                id: fixture_capture.link,
                link_ends: LinkEnds {
                    output_node: producer,
                    input_node: stream_id,
                },
            },
            Change::StreamActivityChanged {
                id: stream_id,
                stream_activity: StreamActivity::Running {
                    since: fixture_capture.since,
                },
            },
        ])
        .map(GraphChange::from)
        .collect()
}
