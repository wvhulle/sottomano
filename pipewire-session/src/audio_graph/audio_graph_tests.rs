use super::*;
use crate::{
    level_resolution::{LevelChange, cubic},
    object_listeners::default_node_direction,
};

fn resolved_percent(channel: &DefaultChannel) -> i64 {
    let DefaultChannel::Resolved(levels) = channel else {
        panic!("the default channel resolves to a node");
    };
    levels.percent
}

fn node(direction: DeviceFlow, name: &str, volumes: &[f32]) -> AudioNode {
    AudioNode {
        direction,
        name: name.to_owned(),
        description: DeviceDescription::Described(name.to_owned()),
        device: NodeDevice::Deviceless,
        props_kind: KindHint::Unhinted,
        serial: ObjectSerial::known(0),
        placement: NodePlacement::Unrouted,
        levels: Levels {
            channel_volumes: volumes.to_vec(),
            mute_state: MuteState::Audible,
        },
    }
}

#[test]
fn a_headset_connect_then_disconnect_round_trips() {
    let mut graph = AudioGraph::default();
    graph.apply(GraphChange::from(Change::NodeAdded {
        id: GlobalId::from(58),
        node: AudioNode {
            serial: ObjectSerial::known(58),
            ..node(DeviceFlow::Input, "mic1", &[cubic(60)])
        },
    }));
    graph.apply(GraphChange::from(Change::DefaultChanged(
        DefaultNodeChange::Named {
            direction: DeviceFlow::Input,
            name: "mic1".to_owned(),
        },
    )));

    assert_eq!(resolved_percent(&graph.source()), 60);

    graph.apply(GraphChange::from(Change::NodeAdded {
        id: GlobalId::from(97),
        node: AudioNode {
            serial: ObjectSerial::known(1593),
            ..node(DeviceFlow::Input, "bluez_in", &[])
        },
    }));
    graph.apply(GraphChange::from(Change::NodePlaced {
        id: GlobalId::from(97),
        placement: RoutePlacement {
            device: GlobalId::from(93),
            route_device: 0,
        },
    }));
    graph.apply(GraphChange::from(Change::RouteLevelsChanged {
        device: GlobalId::from(93),
        route: RouteLevels {
            index: 0,
            route_device: 0,
            port_kind: KindHint::Unhinted,
            update: LevelsUpdate {
                changes: vec![
                    LevelChange::Volumes(vec![cubic(35)]),
                    LevelChange::Mute(MuteState::Audible),
                ],
            },
        },
    }));
    graph.apply(GraphChange::from(Change::DefaultChanged(
        DefaultNodeChange::Named {
            direction: DeviceFlow::Input,
            name: "bluez_in".to_owned(),
        },
    )));

    assert_eq!(resolved_percent(&graph.source()), 35);

    graph.apply(GraphChange::from(Change::ObjectRemoved(GlobalId::from(97))));

    graph.apply(GraphChange::from(Change::ObjectRemoved(GlobalId::from(93))));

    assert_eq!(graph.source(), DefaultChannel::Listing);

    graph.apply(GraphChange::from(Change::DefaultChanged(
        DefaultNodeChange::Named {
            direction: DeviceFlow::Input,
            name: "mic1".to_owned(),
        },
    )));

    assert_eq!(resolved_percent(&graph.source()), 60);
}

#[test]
fn a_bluez_profile_switch_recovers_the_sample() {
    let mut graph = AudioGraph::default();
    graph.apply(GraphChange::from(Change::NodeAdded {
        id: GlobalId::from(97),
        node: AudioNode {
            serial: ObjectSerial::known(1593),
            ..node(DeviceFlow::Input, "bluez_in", &[cubic(35)])
        },
    }));
    graph.apply(GraphChange::from(Change::DefaultChanged(
        DefaultNodeChange::Named {
            direction: DeviceFlow::Input,
            name: "bluez_in".to_owned(),
        },
    )));

    assert_eq!(resolved_percent(&graph.source()), 35);

    graph.apply(GraphChange::from(Change::ObjectRemoved(GlobalId::from(97))));

    assert_eq!(graph.source(), DefaultChannel::Listing);

    graph.apply(GraphChange::from(Change::NodeAdded {
        id: GlobalId::from(101),
        node: AudioNode {
            serial: ObjectSerial::known(29349),
            ..node(DeviceFlow::Input, "bluez_in", &[cubic(35)])
        },
    }));

    assert_eq!(resolved_percent(&graph.source()), 35);
}

#[test]
fn a_metadata_clear_never_forgets_the_default() {
    let mut graph = AudioGraph::default();
    graph.apply(GraphChange::from(Change::NodeAdded {
        id: GlobalId::from(56),
        node: node(DeviceFlow::Output, "speaker", &[cubic(54)]),
    }));
    graph.apply(GraphChange::from(Change::DefaultChanged(
        DefaultNodeChange::Named {
            direction: DeviceFlow::Output,
            name: "speaker".to_owned(),
        },
    )));

    assert!(default_node_direction("default.configured.audio.sink").is_none());
    assert_eq!(resolved_percent(&graph.sink()), 54);
    graph.apply(GraphChange::from(Change::ObjectRemoved(GlobalId::from(56))));

    assert_eq!(graph.sink(), DefaultChannel::Listing);
}

#[test]
fn a_settled_graph_tells_an_unchosen_default_from_a_missing_device() {
    let mut graph = AudioGraph::default();
    graph.apply(GraphChange::from(Change::NodeAdded {
        id: GlobalId::from(56),
        node: node(DeviceFlow::Output, "speaker", &[cubic(54)]),
    }));

    assert_eq!(graph.sink(), DefaultChannel::Listing);
    assert_eq!(graph.unchosen_defaults(), UnchosenDefaults::Neither);

    graph.apply(GraphChange::from(Change::EnumerationSettled));

    assert_eq!(graph.sink(), DefaultChannel::Unchosen);
    assert_eq!(graph.source(), DefaultChannel::NoDevice);
    assert_eq!(graph.unchosen_defaults(), UnchosenDefaults::Output);

    graph.apply(GraphChange::from(Change::DefaultChanged(
        DefaultNodeChange::Named {
            direction: DeviceFlow::Output,
            name: "speaker".to_owned(),
        },
    )));

    assert_eq!(resolved_percent(&graph.sink()), 54);
    assert_eq!(graph.unchosen_defaults(), UnchosenDefaults::Neither);
}

fn recording_stream(owner: StreamOwner, flow: StreamFlow) -> AppStream {
    AppStream {
        owner,
        serial: ObjectSerial::known(0),
        flow,
        application: ApplicationName::Unnamed,
        stream_activity: StreamActivity::Idle,
        levels: Levels::default(),
    }
}

fn running() -> StreamActivity {
    StreamActivity::Running {
        since: SystemTime::UNIX_EPOCH,
    }
}

fn captured_media(graph: &AudioGraph, process: ProcessId) -> Vec<CapturedMedium> {
    graph
        .process_captures(process)
        .captures
        .iter()
        .map(|app_capture| app_capture.medium)
        .collect()
}

#[test]
fn a_running_stream_linked_to_a_source_records_the_microphone() {
    let mut graph = AudioGraph::default();
    graph.apply(GraphChange::from(Change::NodeAdded {
        id: GlobalId::from(49),
        node: node(DeviceFlow::Input, "mic", &[]),
    }));
    graph.apply(GraphChange::from(Change::ClientKnown {
        id: GlobalId::from(80),
        client: KnownClient {
            process: ProcessId::known(4242),
            application: ApplicationName::Named("Recorder".to_owned()),
        },
    }));
    graph.apply(GraphChange::from(Change::StreamAdded {
        id: GlobalId::from(119),
        stream: recording_stream(
            StreamOwner::Client(GlobalId::from(80)),
            StreamFlow::AudioRecording,
        ),
    }));
    graph.apply(GraphChange::from(Change::LinkAdded {
        id: GlobalId::from(143),
        link_ends: LinkEnds {
            output_node: GlobalId::from(49),
            input_node: GlobalId::from(119),
        },
    }));

    assert!(captured_media(&graph, ProcessId::known(4242)).is_empty());

    graph.apply(GraphChange::from(Change::StreamActivityChanged {
        id: GlobalId::from(119),
        stream_activity: running(),
    }));

    assert_eq!(
        captured_media(&graph, ProcessId::known(4242)),
        vec![CapturedMedium::Microphone]
    );
    assert_eq!(
        graph.process_captures(ProcessId::known(4242)).application,
        ApplicationName::Named("Recorder".to_owned())
    );

    graph.apply(GraphChange::from(Change::ObjectRemoved(GlobalId::from(
        143,
    ))));

    assert!(captured_media(&graph, ProcessId::known(4242)).is_empty());
}

#[test]
fn a_stream_recording_a_sink_monitor_is_no_microphone() {
    let mut graph = AudioGraph::default();
    graph.apply(GraphChange::from(Change::NodeAdded {
        id: GlobalId::from(48),
        node: node(DeviceFlow::Output, "speaker", &[]),
    }));
    graph.apply(GraphChange::from(Change::StreamAdded {
        id: GlobalId::from(149),
        stream: recording_stream(
            StreamOwner::Process(ProcessId::known(7)),
            StreamFlow::AudioRecording,
        ),
    }));
    graph.apply(GraphChange::from(Change::LinkAdded {
        id: GlobalId::from(108),
        link_ends: LinkEnds {
            output_node: GlobalId::from(48),
            input_node: GlobalId::from(149),
        },
    }));
    graph.apply(GraphChange::from(Change::StreamActivityChanged {
        id: GlobalId::from(149),
        stream_activity: running(),
    }));

    assert!(captured_media(&graph, ProcessId::known(7)).is_empty());
}

struct RecordingLink {
    stream: GlobalId,
    producer: GlobalId,
    link: GlobalId,
}

#[test]
fn video_producers_decide_between_camera_and_screen() {
    let mut graph = AudioGraph::default();
    graph.apply(GraphChange::from(Change::VideoSourceAdded {
        id: GlobalId::from(400),
        video_source: VideoSourceNode {
            producer: VideoProducer::Camera(CameraDevice::Path("/dev/video0".into())),
            description: DeviceDescription::Described("webcam".to_owned()),
        },
    }));
    graph.apply(GraphChange::from(Change::VideoSourceAdded {
        id: GlobalId::from(500),
        video_source: VideoSourceNode {
            producer: VideoProducer::Screen,
            description: DeviceDescription::Undescribed,
        },
    }));
    [
        RecordingLink {
            stream: GlobalId::from(410),
            producer: GlobalId::from(400),
            link: GlobalId::from(411),
        },
        RecordingLink {
            stream: GlobalId::from(510),
            producer: GlobalId::from(500),
            link: GlobalId::from(511),
        },
    ]
    .into_iter()
    .for_each(
        |RecordingLink {
             stream: stream_id,
             producer: producer_id,
             link,
         }| {
            graph.apply(GraphChange::from(Change::StreamAdded {
                id: stream_id,
                stream: recording_stream(
                    StreamOwner::Process(ProcessId::known(9)),
                    StreamFlow::VideoRecording,
                ),
            }));
            graph.apply(GraphChange::from(Change::LinkAdded {
                id: link,
                link_ends: LinkEnds {
                    output_node: producer_id,
                    input_node: stream_id,
                },
            }));
            graph.apply(GraphChange::from(Change::StreamActivityChanged {
                id: stream_id,
                stream_activity: running(),
            }));
        },
    );

    assert_eq!(
        captured_media(&graph, ProcessId::known(9)),
        vec![CapturedMedium::Camera, CapturedMedium::Screen]
    );
}

#[test]
fn a_running_stream_keeps_its_start_time() {
    let mut graph = AudioGraph::default();
    graph.apply(GraphChange::from(Change::StreamAdded {
        id: GlobalId::from(1),
        stream: recording_stream(
            StreamOwner::Process(ProcessId::known(3)),
            StreamFlow::AudioRecording,
        ),
    }));
    graph.apply(GraphChange::from(Change::StreamActivityChanged {
        id: GlobalId::from(1),
        stream_activity: running(),
    }));
    graph.apply(GraphChange::from(Change::StreamActivityChanged {
        id: GlobalId::from(1),
        stream_activity: StreamActivity::Running {
            since: SystemTime::now(),
        },
    }));

    assert_eq!(graph.streams[&GlobalId::from(1)].stream_activity, running());
}
