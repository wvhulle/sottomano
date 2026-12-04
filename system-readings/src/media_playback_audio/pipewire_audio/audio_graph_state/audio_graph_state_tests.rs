use super::*;
use crate::media_playback_audio::pipewire_audio::{
    graph_proxy_listeners::default_node_change,
    level_command_writes::{LevelChange, cubic},
};

fn resolved_percent(channel: &DefaultChannel) -> i64 {
    let DefaultChannel::Resolved(levels) = channel else {
        panic!("the default channel resolves to a node");
    };
    levels.percent
}

fn node(direction: Direction, name: &str, volumes: &[f32]) -> AudioNode {
    AudioNode {
        direction,
        name: name.to_owned(),
        description: DeviceDescription::Described(name.to_owned()),
        device: NodeDevice::Deviceless,
        props_kind: KindHint::Unhinted,
        serial: 0,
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
    graph.add_node(
        58,
        AudioNode {
            serial: 58,
            ..node(Direction::Input, "mic1", &[cubic(60)])
        },
    );
    graph.set_default(DefaultNodeChange::Named {
        direction: Direction::Input,
        name: "mic1".to_owned(),
    });

    assert_eq!(resolved_percent(&graph.audio_state().source), 60);

    graph.add_node(
        97,
        AudioNode {
            serial: 1593,
            ..node(Direction::Input, "bluez_in", &[])
        },
    );
    graph.set_placement(
        97,
        RoutePlacement {
            device: 93,
            route_device: 0,
        },
    );
    graph.merge_route_levels(
        93,
        RouteLevels {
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
    );
    graph.set_default(DefaultNodeChange::Named {
        direction: Direction::Input,
        name: "bluez_in".to_owned(),
    });

    assert_eq!(resolved_percent(&graph.audio_state().source), 35);

    graph.remove_object(97);

    graph.remove_object(93);

    assert_eq!(graph.audio_state().source, DefaultChannel::Unresolved);

    graph.set_default(DefaultNodeChange::Named {
        direction: Direction::Input,
        name: "mic1".to_owned(),
    });

    assert_eq!(resolved_percent(&graph.audio_state().source), 60);
}

#[test]
fn a_bluez_profile_switch_recovers_the_sample() {
    let mut graph = AudioGraph::default();
    graph.add_node(
        97,
        AudioNode {
            serial: 1593,
            ..node(Direction::Input, "bluez_in", &[cubic(35)])
        },
    );
    graph.set_default(DefaultNodeChange::Named {
        direction: Direction::Input,
        name: "bluez_in".to_owned(),
    });

    assert_eq!(resolved_percent(&graph.audio_state().source), 35);

    graph.remove_object(97);

    assert_eq!(graph.audio_state().source, DefaultChannel::Unresolved);

    graph.add_node(
        101,
        AudioNode {
            serial: 29349,
            ..node(Direction::Input, "bluez_in", &[cubic(35)])
        },
    );

    assert_eq!(resolved_percent(&graph.audio_state().source), 35);
}

#[test]
fn a_metadata_clear_never_forgets_the_default() {
    let mut graph = AudioGraph::default();
    graph.add_node(56, node(Direction::Output, "speaker", &[cubic(54)]));
    graph.set_default(DefaultNodeChange::Named {
        direction: Direction::Output,
        name: "speaker".to_owned(),
    });

    assert!(default_node_change(None, None).is_none());
    assert_eq!(resolved_percent(&graph.audio_state().sink), 54);
    graph.remove_object(56);

    assert_eq!(graph.audio_state().sink, DefaultChannel::Unresolved);
}
