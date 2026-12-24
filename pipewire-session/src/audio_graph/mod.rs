use std::{collections::HashMap, time::SystemTime};

pub use self::{
    capture_streams::{AppCapture, CapturedMedium, WindowCapture},
    default_candidates::{AudioNodeName, DefaultCandidate, DefaultStanding},
    graph_events::{AppliedChange, GraphChange},
};
pub(crate) use self::{
    capture_streams::{CameraDevice, VideoProducer, VideoSourceNode},
    default_candidates::{EnumeratedRoute, PortAvailability},
    graph_events::Change,
};
use super::{
    ChannelLevels, DefaultChannel, DeviceDescription, DeviceFlow, MuteState, OutputKind,
    UnchosenDefaults, WindowAudio,
    level_resolution::LevelChange,
    object_props::{ApplicationName, GlobalId, ObjectSerial, ProcessId},
    peak_meters::Peaks,
    spectrum_taps::StreamSpectrum,
};

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Levels {
    pub(crate) channel_volumes: Vec<f32>,
    pub(crate) mute_state: MuteState,
}

impl Levels {
    pub(crate) fn percent(&self) -> i64 {
        let Some(&cubic) = self.channel_volumes.first() else {
            return 0;
        };
        #[allow(clippy::cast_possible_truncation)]
        let percent = (cubic.cbrt() * 100.0).round() as i64;
        percent.clamp(0, 100)
    }

    pub(crate) fn merge(&mut self, update: LevelsUpdate) {
        for change in update.changes {
            match change {
                LevelChange::Volumes(volumes) => self.channel_volumes = volumes,
                LevelChange::Mute(mute_state) => self.mute_state = mute_state,
            }
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct LevelsUpdate {
    pub(crate) changes: Vec<LevelChange>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KindHint {
    Hinted(OutputKind),
    Unhinted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NodeDevice {
    Device(GlobalId),
    Deviceless,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NodePlacement {
    Routed(RoutePlacement),
    Unrouted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StreamOwner {
    Process(ProcessId),
    Client(GlobalId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StreamFlow {
    Playback,
    AudioRecording,
    VideoRecording,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RoutePlacement {
    pub(crate) device: GlobalId,
    pub(crate) route_device: u32,
}

#[derive(Debug, Clone)]
pub(crate) struct AudioNode {
    pub(crate) direction: DeviceFlow,
    pub(crate) name: String,
    pub(crate) description: DeviceDescription,
    pub(crate) device: NodeDevice,
    pub(crate) props_kind: KindHint,
    pub(crate) serial: ObjectSerial,
    pub(crate) placement: NodePlacement,
    pub(crate) levels: Levels,
}

#[derive(Debug, Clone)]
pub(crate) struct Route {
    pub(crate) index: u32,
    pub(crate) port_kind: KindHint,
    pub(crate) levels: Levels,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KnownClient {
    pub(crate) process: ProcessId,
    pub(crate) application: ApplicationName,
}

#[derive(Debug, Clone)]
pub(crate) struct AppStream {
    pub(crate) owner: StreamOwner,
    pub(crate) serial: ObjectSerial,
    pub(crate) flow: StreamFlow,
    pub(crate) application: ApplicationName,
    pub(crate) stream_activity: StreamActivity,
    pub(crate) levels: Levels,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LinkEnds {
    pub(crate) output_node: GlobalId,
    pub(crate) input_node: GlobalId,
}

#[derive(Debug, Clone, Default)]
pub struct AudioGraph {
    pub(crate) nodes: HashMap<GlobalId, AudioNode>,
    pub(crate) streams: HashMap<GlobalId, AppStream>,
    routes: HashMap<GlobalId, HashMap<u32, Route>>,
    enumerated_routes: HashMap<GlobalId, HashMap<u32, EnumeratedRoute>>,
    device_kinds: HashMap<GlobalId, OutputKind>,
    default_names: HashMap<DeviceFlow, String>,
    clients: HashMap<GlobalId, KnownClient>,
    links: HashMap<GlobalId, LinkEnds>,
    video_sources: HashMap<GlobalId, VideoSourceNode>,
    pub(crate) stream_spectra: HashMap<GlobalId, StreamSpectrum>,
    pub peaks: Peaks,
    pub daemon_process: DaemonProcess,
    listing: GraphListing,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum GraphListing {
    #[default]
    Listing,
    Settled,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DaemonProcess {
    Known(ProcessId),
    #[default]
    Unknown,
}

pub(crate) struct DefaultNode<'graph> {
    pub(crate) id: GlobalId,
    pub(crate) node: &'graph AudioNode,
}

impl AudioGraph {
    pub(crate) fn stream_application(&self, stream: &AppStream) -> ApplicationName {
        if let ApplicationName::Named(_) = stream.application {
            return stream.application.clone();
        }
        match stream.owner {
            StreamOwner::Process(_) => ApplicationName::Unnamed,
            StreamOwner::Client(client) => self
                .clients
                .get(&client)
                .map_or(ApplicationName::Unnamed, |known| known.application.clone()),
        }
    }

    pub(crate) fn stream_process(&self, stream: &AppStream) -> Option<ProcessId> {
        match stream.owner {
            StreamOwner::Process(process) => Some(process),
            StreamOwner::Client(client) => self.clients.get(&client).map(|known| known.process),
        }
    }

    fn process_streams(&self, flow: StreamFlow) -> impl Iterator<Item = ProcessStream<'_>> {
        self.streams
            .iter()
            .filter(move |(_, stream)| stream.flow == flow)
            .filter_map(|(id, stream)| {
                Some(ProcessStream {
                    id: *id,
                    process: self.stream_process(stream)?,
                    stream,
                })
            })
    }

    pub(crate) fn default_name(&self, direction: DeviceFlow) -> Option<&str> {
        self.default_names.get(&direction).map(String::as_str)
    }

    pub(crate) fn node_count(&self, direction: DeviceFlow) -> usize {
        self.nodes
            .values()
            .filter(|node| node.direction == direction)
            .count()
    }

    pub(crate) fn default_node(&self, direction: DeviceFlow) -> Option<DefaultNode<'_>> {
        let name = self.default_name(direction)?;
        self.nodes
            .iter()
            .filter(|(_, node)| node.name == name)
            .max_by_key(|(id, node)| (node.serial, **id))
            .map(|(id, node)| DefaultNode { id: *id, node })
    }

    pub(crate) fn active_route(&self, node: &AudioNode) -> Option<&Route> {
        let NodePlacement::Routed(placement) = &node.placement else {
            return None;
        };
        self.routes
            .get(&placement.device)?
            .get(&placement.route_device)
    }

    pub(crate) fn effective_levels<'graph>(
        &'graph self,
        node: &'graph AudioNode,
    ) -> &'graph Levels {
        self.active_route(node)
            .map_or(&node.levels, |route| &route.levels)
    }

    fn channel_levels(&self, direction: DeviceFlow) -> DefaultChannel {
        let Some(DefaultNode { node, .. }) = self.default_node(direction) else {
            return match self.listing {
                GraphListing::Listing => DefaultChannel::Listing,
                GraphListing::Settled => match self.node_count(direction) {
                    0 => DefaultChannel::NoDevice,
                    _ => DefaultChannel::Unchosen,
                },
            };
        };
        let levels = self.effective_levels(node);
        let percent = levels.percent();
        DefaultChannel::Resolved(ChannelLevels {
            percent,
            mute_state: if levels.mute_state == MuteState::Muted || percent == 0 {
                MuteState::Muted
            } else {
                MuteState::Audible
            },
            device: node.description.clone(),
        })
    }

    fn resolved_output_kind(&self, node: &AudioNode) -> OutputKind {
        if let Some(route) = self.active_route(node)
            && let KindHint::Hinted(port_kind) = route.port_kind
        {
            return port_kind;
        }
        if let KindHint::Hinted(props_kind) = node.props_kind {
            return props_kind;
        }
        if let NodeDevice::Device(device_id) = node.device
            && let Some(device_kind) = self.device_kinds.get(&device_id)
        {
            return *device_kind;
        }
        OutputKind::from(node.name.as_str())
    }

    #[must_use]
    pub fn sink(&self) -> DefaultChannel {
        self.channel_levels(DeviceFlow::Output)
    }

    #[must_use]
    pub fn source(&self) -> DefaultChannel {
        self.channel_levels(DeviceFlow::Input)
    }

    #[must_use]
    pub fn unchosen_defaults(&self) -> UnchosenDefaults {
        match (self.sink(), self.source()) {
            (DefaultChannel::Unchosen, DefaultChannel::Unchosen) => UnchosenDefaults::Both,
            (DefaultChannel::Unchosen, _) => UnchosenDefaults::Output,
            (_, DefaultChannel::Unchosen) => UnchosenDefaults::Input,
            _ => UnchosenDefaults::Neither,
        }
    }

    #[must_use]
    pub fn output_kind(&self) -> OutputKind {
        self.default_node(DeviceFlow::Output)
            .map(|default_sink| self.resolved_output_kind(default_sink.node))
            .unwrap_or_default()
    }

    #[must_use]
    pub fn process_audio(&self, process: ProcessId) -> Option<WindowAudio> {
        let process_streams: Vec<&AppStream> = self
            .process_streams(StreamFlow::Playback)
            .filter(|process_stream| process_stream.process == process)
            .map(|process_stream| process_stream.stream)
            .collect();
        if process_streams.is_empty() {
            return None;
        }
        Some(
            if process_streams
                .iter()
                .all(|stream| stream.levels.mute_state == MuteState::Muted)
            {
                WindowAudio::Muted
            } else if process_streams
                .iter()
                .any(|stream| matches!(stream.stream_activity, StreamActivity::Running { .. }))
            {
                WindowAudio::Audible
            } else {
                WindowAudio::Silent
            },
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DefaultNodeChange {
    Named { direction: DeviceFlow, name: String },
    Cleared { direction: DeviceFlow },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RouteLevels {
    pub(crate) index: u32,
    pub(crate) route_device: u32,
    pub(crate) port_kind: KindHint,
    pub(crate) update: LevelsUpdate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum StreamActivity {
    Running {
        since: SystemTime,
    },
    #[default]
    Idle,
}

pub(crate) struct ProcessStream<'graph> {
    pub(crate) id: GlobalId,
    pub(crate) process: ProcessId,
    pub(crate) stream: &'graph AppStream,
}

mod capture_streams;
mod default_candidates;
mod graph_events;

#[cfg(test)]
mod audio_graph_tests;
#[cfg(test)]
mod default_candidates_tests;
