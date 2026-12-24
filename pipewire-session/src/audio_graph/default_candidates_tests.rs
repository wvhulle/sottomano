use super::*;

const SOUND_CARD: GlobalId = GlobalId::known(56);
const SPEAKER_NODE: GlobalId = GlobalId::known(60);
const MICROPHONE_NODE: GlobalId = GlobalId::known(63);
const SPEAKER_ROUTE_DEVICE: u32 = 11;
const MICROPHONE_ROUTE_DEVICE: u32 = 14;

fn routed_node(flow: DeviceFlow, name: &str, route_device: u32) -> AudioNode {
    AudioNode {
        direction: flow,
        name: name.to_owned(),
        description: DeviceDescription::Described(name.to_owned()),
        device: NodeDevice::Device(SOUND_CARD),
        props_kind: KindHint::Unhinted,
        serial: ObjectSerial::known(0),
        placement: NodePlacement::Routed(RoutePlacement {
            device: SOUND_CARD,
            route_device,
        }),
        levels: Levels::default(),
    }
}

fn enumerated(index: u32, route_device: u32, availability: PortAvailability) -> GraphChange {
    GraphChange::from(Change::RouteEnumerated {
        device: SOUND_CARD,
        route: EnumeratedRoute {
            index,
            route_devices: vec![route_device],
            availability,
        },
    })
}

fn sound_card_graph() -> AudioGraph {
    let mut graph = AudioGraph::default();
    graph.apply(GraphChange::from(Change::NodeAdded {
        id: SPEAKER_NODE,
        node: routed_node(DeviceFlow::Output, "speakers", SPEAKER_ROUTE_DEVICE),
    }));
    graph.apply(GraphChange::from(Change::NodeAdded {
        id: MICROPHONE_NODE,
        node: routed_node(DeviceFlow::Input, "microphone", MICROPHONE_ROUTE_DEVICE),
    }));
    graph
}

fn standings(graph: &AudioGraph) -> Vec<DefaultStanding> {
    graph
        .default_candidates()
        .into_iter()
        .map(|candidate| candidate.standing)
        .collect()
}

#[test]
fn a_node_whose_only_route_is_unplugged_cannot_be_chosen() {
    let mut graph = sound_card_graph();
    graph.apply(enumerated(
        1,
        SPEAKER_ROUTE_DEVICE,
        PortAvailability::Available,
    ));
    graph.apply(enumerated(
        4,
        MICROPHONE_ROUTE_DEVICE,
        PortAvailability::Unplugged,
    ));

    assert_eq!(
        standings(&graph),
        [DefaultStanding::Selectable, DefaultStanding::Unplugged]
    );
}

#[test]
fn a_node_no_route_serves_stays_selectable() {
    let mut graph = sound_card_graph();
    graph.apply(enumerated(
        1,
        SPEAKER_ROUTE_DEVICE,
        PortAvailability::Unplugged,
    ));

    assert_eq!(
        standings(&graph),
        [DefaultStanding::Unplugged, DefaultStanding::Selectable]
    );
}

#[test]
fn the_active_route_decides_over_other_serving_routes() {
    let mut graph = sound_card_graph();
    graph.apply(enumerated(
        1,
        SPEAKER_ROUTE_DEVICE,
        PortAvailability::Unplugged,
    ));
    graph.apply(enumerated(
        2,
        SPEAKER_ROUTE_DEVICE,
        PortAvailability::Available,
    ));
    graph.apply(GraphChange::from(Change::RouteLevelsChanged {
        device: SOUND_CARD,
        route: RouteLevels {
            index: 1,
            route_device: SPEAKER_ROUTE_DEVICE,
            port_kind: KindHint::Unhinted,
            update: LevelsUpdate::default(),
        },
    }));

    assert_eq!(
        standings(&graph),
        [DefaultStanding::Unplugged, DefaultStanding::Selectable]
    );
}

#[test]
fn the_published_default_is_marked_among_the_candidates() {
    let mut graph = sound_card_graph();
    graph.apply(GraphChange::from(Change::DefaultChanged(
        DefaultNodeChange::Named {
            direction: DeviceFlow::Output,
            name: "speakers".to_owned(),
        },
    )));

    assert_eq!(
        standings(&graph),
        [DefaultStanding::Default, DefaultStanding::Selectable]
    );
}
