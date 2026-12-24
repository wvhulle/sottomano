use std::{collections::HashMap, time::SystemTime};

use pipewire::{
    client::{Client, ClientInfoRef, ClientListener},
    device::{Device, DeviceChangeMask, DeviceInfoRef, DeviceListener},
    link::{Link, LinkInfoRef, LinkListener},
    metadata::{Metadata, MetadataListener},
    node::{Node, NodeInfoRef, NodeListener, NodeState},
    properties::PropertiesBox,
    proxy::ProxyT,
    registry::GlobalObject,
    spa::{param::ParamType, utils::dict::DictRef},
    types::ObjectType,
};

use super::{
    DeviceFlow,
    audio_graph::{
        AppStream, AudioNode, Change, DefaultNodeChange, KindHint, KnownClient, Levels, LinkEnds,
        NodeDevice, NodePlacement, RoutePlacement, StreamActivity, StreamFlow, StreamOwner,
        VideoProducer, VideoSourceNode,
    },
    level_pods::{parse_enumerated_route, parse_props, parse_route},
    object_props::{
        ClientProps, DefaultNodeTarget, DeviceApi, DeviceProps, GlobalId, GlobalSerial, MediaClass,
        MetadataName, MetadataProps, NodePassivity, NodeProps, decoded_props,
    },
    publish_change,
    session_driver::{LoopMessage, PipewireDriver, forward},
};

pub(crate) struct Bound<Proxy, Listener> {
    _listener: Listener,
    pub(crate) proxy: Proxy,
}

#[derive(Default)]
pub(crate) struct Proxies {
    pub(crate) nodes: HashMap<GlobalId, Bound<Node, NodeListener>>,
    pub(crate) devices: HashMap<GlobalId, Bound<Device, DeviceListener>>,
    clients: HashMap<GlobalId, Bound<Client, ClientListener>>,
    links: HashMap<GlobalId, Bound<Link, LinkListener>>,
    pub(crate) defaults: Vec<Bound<Metadata, MetadataListener>>,
}

impl Proxies {
    pub(crate) fn remove(&mut self, id: GlobalId) {
        self.nodes.remove(&id);
        self.devices.remove(&id);
        self.clients.remove(&id);
        self.links.remove(&id);
    }
}

fn node_stream_activity(info: &NodeInfoRef) -> StreamActivity {
    match info.state() {
        NodeState::Running => StreamActivity::Running {
            since: SystemTime::now(),
        },
        _ => StreamActivity::Idle,
    }
}

impl PipewireDriver {
    pub(crate) fn track_global(&mut self, global: &GlobalObject<PropertiesBox>) {
        let Some(props) = global.props.as_ref().map(AsRef::as_ref) else {
            return;
        };
        match global.type_ {
            ObjectType::Node => self.track_node(global, props),
            ObjectType::Device => self.track_device(global, props),
            ObjectType::Metadata => self.track_defaults(global, props),
            ObjectType::Client => self.track_client(global),
            ObjectType::Link => self.track_link(global),
            _ => {}
        }
    }

    fn bind<Proxy: ProxyT>(
        &self,
        global: &GlobalObject<PropertiesBox>,
        object: &str,
    ) -> Option<Proxy> {
        self.registry
            .bind::<Proxy, _>(global)
            .inspect_err(|bind_error| {
                tracing::warn!(object, id = global.id, error = %bind_error, "audio: bind failed");
            })
            .ok()
    }

    fn track_node(&mut self, global: &GlobalObject<PropertiesBox>, props: &DictRef) {
        let id = GlobalId::from(global.id);
        let Some(node_props) = decoded_props::<NodeProps>(props, "node") else {
            return;
        };
        match node_props.media_class {
            MediaClass::AudioSink => {
                self.track_audio_node(global, props, &node_props, DeviceFlow::Output);
            }
            MediaClass::AudioSource => {
                self.track_audio_node(global, props, &node_props, DeviceFlow::Input);
            }
            MediaClass::StreamOutputAudio => self.track_stream(global, props, StreamFlow::Playback),
            MediaClass::StreamInputAudio => {
                self.track_stream(global, props, StreamFlow::AudioRecording);
            }
            MediaClass::StreamInputVideo => {
                self.track_stream(global, props, StreamFlow::VideoRecording);
            }
            MediaClass::VideoSource | MediaClass::StreamOutputVideo => {
                let producer = match node_props.device_api {
                    DeviceApi::V4l2 | DeviceApi::Libcamera => {
                        VideoProducer::Camera(node_props.camera_device())
                    }
                    DeviceApi::Other => VideoProducer::Screen,
                };
                let video_source = VideoSourceNode {
                    producer,
                    description: node_props.description(),
                };
                publish_change(&self.events, Change::VideoSourceAdded { id, video_source });
            }
            MediaClass::AudioDevice | MediaClass::Unhandled => {}
        }
    }

    fn track_audio_node(
        &mut self,
        global: &GlobalObject<PropertiesBox>,
        props: &DictRef,
        node_props: &NodeProps,
        direction: DeviceFlow,
    ) {
        let id = GlobalId::from(global.id);
        let Some(name) = node_props.node_name.clone() else {
            return;
        };
        let Some(GlobalSerial { object_serial }) = decoded_props(props, "node serial") else {
            return;
        };
        let node = AudioNode {
            direction,
            name,
            description: node_props.description(),
            device: node_props
                .device_id
                .map_or(NodeDevice::Deviceless, |device_id| {
                    NodeDevice::Device(device_id)
                }),
            props_kind: KindHint::Unhinted,
            serial: object_serial,
            placement: NodePlacement::Unrouted,
            levels: Levels::default(),
        };
        let on_info = {
            let events = self.events.clone();
            move |info: &NodeInfoRef| {
                let Some(info_props) = info
                    .props()
                    .and_then(|props| decoded_props::<NodeProps>(props, "node info"))
                else {
                    return;
                };
                if let Some(device_id) = info_props.device_id
                    && let Some(route_device) = info_props.card_profile_device
                {
                    let placement = RoutePlacement {
                        device: device_id,
                        route_device,
                    };
                    publish_change(&events, Change::NodePlaced { id, placement });
                }
                if let Some(kind) = info_props.output_kind() {
                    publish_change(&events, Change::NodeKindHinted { id, kind });
                }
            }
        };
        publish_change(&self.events, Change::NodeAdded { id, node });
        self.bind_levelled_node(global, "node", on_info);
    }

    fn track_stream(
        &mut self,
        global: &GlobalObject<PropertiesBox>,
        props: &DictRef,
        flow: StreamFlow,
    ) {
        let id = GlobalId::from(global.id);
        let Some(GlobalSerial { object_serial }) = decoded_props(props, "stream serial") else {
            return;
        };
        let on_info = {
            let events = self.events.clone();
            move |info: &NodeInfoRef| {
                if let Some(info_props) = info
                    .props()
                    .and_then(|props| decoded_props::<NodeProps>(props, "stream info"))
                    && info_props.passivity == NodePassivity::Driving
                {
                    let owner = if let Some(process) = info_props.process_id {
                        StreamOwner::Process(process)
                    } else if let Some(client) = info_props.client_id {
                        StreamOwner::Client(client)
                    } else {
                        return;
                    };
                    let stream = AppStream {
                        owner,
                        serial: object_serial,
                        flow,
                        application: info_props.application(),
                        stream_activity: StreamActivity::Idle,
                        levels: Levels::default(),
                    };
                    publish_change(&events, Change::StreamAdded { id, stream });
                }
                publish_change(
                    &events,
                    Change::StreamActivityChanged {
                        id,
                        stream_activity: node_stream_activity(info),
                    },
                );
            }
        };
        self.bind_levelled_node(global, "stream", on_info);
    }

    fn bind_levelled_node(
        &mut self,
        global: &GlobalObject<PropertiesBox>,
        object: &str,
        on_info: impl Fn(&NodeInfoRef) + 'static,
    ) {
        let Some(proxy) = self.bind::<Node>(global, object) else {
            return;
        };
        proxy.subscribe_params(&[ParamType::Props]);
        let id = GlobalId::from(global.id);
        let listener = proxy
            .add_listener_local()
            .info(on_info)
            .param({
                let events = self.events.clone();
                move |_, _, _, _, param| {
                    if let Some(update) = param.and_then(parse_props) {
                        publish_change(&events, Change::LevelsChanged { id, update });
                    }
                }
            })
            .register();
        self.proxies.nodes.insert(
            id,
            Bound {
                proxy,
                _listener: listener,
            },
        );
    }

    fn track_client(&mut self, global: &GlobalObject<PropertiesBox>) {
        let Some(proxy) = self.bind::<Client>(global, "client") else {
            return;
        };
        let id = GlobalId::from(global.id);
        let listener = proxy
            .add_listener_local()
            .info({
                let events = self.events.clone();
                move |info: &ClientInfoRef| {
                    if let Some(client_props) = info
                        .props()
                        .and_then(|props| decoded_props::<ClientProps>(props, "client info"))
                        && let Some(process) = client_props.process_id
                    {
                        let client = KnownClient {
                            process,
                            application: client_props.application(),
                        };
                        publish_change(&events, Change::ClientKnown { id, client });
                    }
                }
            })
            .register();
        self.proxies.clients.insert(
            id,
            Bound {
                proxy,
                _listener: listener,
            },
        );
    }

    fn track_link(&mut self, global: &GlobalObject<PropertiesBox>) {
        let Some(proxy) = self.bind::<Link>(global, "link") else {
            return;
        };
        let id = GlobalId::from(global.id);
        let listener = proxy
            .add_listener_local()
            .info({
                let events = self.events.clone();
                move |info: &LinkInfoRef| {
                    let link_ends = LinkEnds {
                        output_node: GlobalId::from(info.output_node_id()),
                        input_node: GlobalId::from(info.input_node_id()),
                    };
                    publish_change(&events, Change::LinkAdded { id, link_ends });
                }
            })
            .register();
        self.proxies.links.insert(
            id,
            Bound {
                proxy,
                _listener: listener,
            },
        );
    }

    fn track_device(&mut self, global: &GlobalObject<PropertiesBox>, props: &DictRef) {
        let Some(DeviceProps {
            media_class: MediaClass::AudioDevice,
            ..
        }) = decoded_props::<DeviceProps>(props, "device")
        else {
            return;
        };
        let Some(proxy) = self.bind::<Device>(global, "device") else {
            return;
        };
        proxy.subscribe_params(&[ParamType::Route]);
        let id = GlobalId::from(global.id);
        let listener = proxy
            .add_listener_local()
            .info({
                let events = self.events.clone();
                let loop_messages = self.loop_messages.clone();
                move |info: &DeviceInfoRef| {
                    if info.change_mask().contains(DeviceChangeMask::PROPS)
                        && let Some(kind) = info
                            .props()
                            .and_then(|props| decoded_props::<DeviceProps>(props, "device info"))
                            .and_then(|device_props| device_props.output_kind())
                    {
                        publish_change(&events, Change::DeviceKindKnown { id, kind });
                    }
                    if info.change_mask().contains(DeviceChangeMask::PARAMS) {
                        forward(&loop_messages, LoopMessage::DeviceParamsChanged(id));
                    }
                }
            })
            .param({
                let events = self.events.clone();
                move |_, param_type, _, _, param| {
                    if param_type == ParamType::Route
                        && let Some(route) = param.and_then(parse_route)
                    {
                        publish_change(&events, Change::RouteLevelsChanged { device: id, route });
                    }
                    if param_type == ParamType::EnumRoute
                        && let Some(route) = param.and_then(parse_enumerated_route)
                    {
                        publish_change(&events, Change::RouteEnumerated { device: id, route });
                    }
                }
            })
            .register();
        proxy.enum_params(0, Some(ParamType::Route), 0, u32::MAX);
        proxy.enum_params(0, Some(ParamType::EnumRoute), 0, u32::MAX);
        self.proxies.devices.insert(
            id,
            Bound {
                proxy,
                _listener: listener,
            },
        );
    }

    fn track_defaults(&mut self, global: &GlobalObject<PropertiesBox>, props: &DictRef) {
        let Some(MetadataProps {
            metadata_name: MetadataName::Defaults,
        }) = decoded_props::<MetadataProps>(props, "metadata")
        else {
            return;
        };
        let Some(proxy) = self.bind::<Metadata>(global, "default metadata") else {
            return;
        };
        let listener = proxy
            .add_listener_local()
            .property({
                let events = self.events.clone();
                move |_, key, _, value| {
                    let Some(direction) = key.and_then(default_node_direction) else {
                        return 0;
                    };
                    let change = value.map_or(DefaultNodeChange::Cleared { direction }, |value| {
                        default_node_change(direction, value)
                    });
                    publish_change(&events, Change::DefaultChanged(change));
                    0
                }
            })
            .register();
        self.proxies.defaults.push(Bound {
            proxy,
            _listener: listener,
        });
    }
}

pub(crate) fn default_node_direction(key: &str) -> Option<DeviceFlow> {
    match key {
        "default.audio.sink" => Some(DeviceFlow::Output),
        "default.audio.source" => Some(DeviceFlow::Input),
        _ => None,
    }
}

fn default_node_change(direction: DeviceFlow, value: &str) -> DefaultNodeChange {
    match serde_json::from_str::<DefaultNodeTarget>(value) {
        Ok(DefaultNodeTarget { name }) => DefaultNodeChange::Named { direction, name },
        Err(error) => {
            tracing::warn!(value, error = %error, "audio: invalid default node metadata");
            DefaultNodeChange::Cleared { direction }
        }
    }
}
