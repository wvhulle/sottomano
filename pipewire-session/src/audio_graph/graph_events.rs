use super::{
    AppStream, AudioGraph, AudioNode, DaemonProcess, DefaultNodeChange, EnumeratedRoute,
    GraphListing, KindHint, KnownClient, Levels, LevelsUpdate, LinkEnds, NodePlacement, Route,
    RouteLevels, RoutePlacement, StreamActivity, VideoSourceNode,
};
use crate::{
    DeviceFlow, OutputKind,
    object_props::{GlobalId, ProcessId},
    peak_meters::PeakLevel,
    spectrum_taps::StreamSpectrum,
};

#[derive(Debug, Clone)]
pub struct GraphChange(Change);

#[derive(Debug, Clone)]
pub(crate) enum Change {
    NodeAdded {
        id: GlobalId,
        node: AudioNode,
    },
    NodePlaced {
        id: GlobalId,
        placement: RoutePlacement,
    },
    NodeKindHinted {
        id: GlobalId,
        kind: OutputKind,
    },
    DeviceKindKnown {
        id: GlobalId,
        kind: OutputKind,
    },
    LevelsChanged {
        id: GlobalId,
        update: LevelsUpdate,
    },
    RouteLevelsChanged {
        device: GlobalId,
        route: RouteLevels,
    },
    RouteEnumerated {
        device: GlobalId,
        route: EnumeratedRoute,
    },
    StreamAdded {
        id: GlobalId,
        stream: AppStream,
    },
    StreamActivityChanged {
        id: GlobalId,
        stream_activity: StreamActivity,
    },
    ClientKnown {
        id: GlobalId,
        client: KnownClient,
    },
    LinkAdded {
        id: GlobalId,
        link_ends: LinkEnds,
    },
    VideoSourceAdded {
        id: GlobalId,
        video_source: VideoSourceNode,
    },
    DefaultChanged(DefaultNodeChange),
    ObjectRemoved(GlobalId),
    EnumerationSettled,
    DaemonKnown(ProcessId),
    SpectrumMeasured {
        stream: GlobalId,
        spectrum: StreamSpectrum,
    },
    SpectrumClosed {
        stream: GlobalId,
    },
    PeakMeasured(PeakLevel),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppliedChange {
    Measured,
    Restructured,
}

impl From<Change> for GraphChange {
    fn from(change: Change) -> Self {
        GraphChange(change)
    }
}

impl AudioGraph {
    pub fn apply(&mut self, graph_change: GraphChange) -> AppliedChange {
        let applied_change = match &graph_change.0 {
            Change::PeakMeasured(_)
            | Change::SpectrumMeasured { .. }
            | Change::SpectrumClosed { .. } => AppliedChange::Measured,
            _ => AppliedChange::Restructured,
        };
        match graph_change.0 {
            Change::NodeAdded { id, node } => {
                self.nodes.insert(id, node);
            }
            Change::NodePlaced { id, placement } => {
                if let Some(node) = self.nodes.get_mut(&id) {
                    node.placement = NodePlacement::Routed(placement);
                }
            }
            Change::NodeKindHinted { id, kind } => {
                if let Some(node) = self.nodes.get_mut(&id) {
                    node.props_kind = KindHint::Hinted(kind);
                }
            }
            Change::DeviceKindKnown { id, kind } => {
                self.device_kinds.insert(id, kind);
            }
            Change::LevelsChanged { id, update } => self.merge_levels(id, update),
            Change::RouteLevelsChanged { device, route } => self.merge_route_levels(device, route),
            Change::RouteEnumerated { device, route } => {
                self.enumerated_routes
                    .entry(device)
                    .or_default()
                    .insert(route.index, route);
            }
            Change::StreamAdded { id, stream } => {
                self.streams.entry(id).or_insert(stream);
            }
            Change::StreamActivityChanged {
                id,
                stream_activity,
            } => self.set_stream_activity(id, stream_activity),
            Change::ClientKnown { id, client } => {
                self.clients.insert(id, client);
            }
            Change::LinkAdded { id, link_ends } => {
                self.links.insert(id, link_ends);
            }
            Change::VideoSourceAdded { id, video_source } => {
                self.video_sources.insert(id, video_source);
            }
            Change::DefaultChanged(DefaultNodeChange::Named { direction, name }) => {
                self.default_names.insert(direction, name);
            }
            Change::DefaultChanged(DefaultNodeChange::Cleared { direction }) => {
                self.default_names.remove(&direction);
            }
            Change::ObjectRemoved(id) => self.remove_object(id),
            Change::EnumerationSettled => {
                self.listing = GraphListing::Settled;
                self.report_missing_defaults();
            }
            Change::DaemonKnown(process) => self.daemon_process = DaemonProcess::Known(process),
            Change::SpectrumMeasured { stream, spectrum } => {
                self.stream_spectra.insert(stream, spectrum);
            }
            Change::SpectrumClosed { stream } => {
                self.stream_spectra.remove(&stream);
            }
            Change::PeakMeasured(peak_level) => self.peaks.apply(peak_level),
        }
        applied_change
    }

    fn merge_levels(&mut self, id: GlobalId, update: LevelsUpdate) {
        if let Some(node) = self.nodes.get_mut(&id) {
            node.levels.merge(update);
        } else if let Some(stream) = self.streams.get_mut(&id) {
            stream.levels.merge(update);
        }
    }

    fn set_stream_activity(&mut self, id: GlobalId, stream_activity: StreamActivity) {
        let Some(stream) = self.streams.get_mut(&id) else {
            return;
        };
        if let StreamActivity::Running { .. } = stream.stream_activity
            && let StreamActivity::Running { .. } = stream_activity
        {
            return;
        }
        stream.stream_activity = stream_activity;
    }

    fn merge_route_levels(&mut self, device: GlobalId, route: RouteLevels) {
        let entry = self
            .routes
            .entry(device)
            .or_default()
            .entry(route.route_device)
            .or_insert_with(|| Route {
                index: route.index,
                port_kind: KindHint::Unhinted,
                levels: Levels::default(),
            });
        entry.index = route.index;
        entry.port_kind = route.port_kind;
        entry.levels.merge(route.update);
    }

    fn remove_object(&mut self, id: GlobalId) {
        let removed_default: Vec<DeviceFlow> = [DeviceFlow::Output, DeviceFlow::Input]
            .into_iter()
            .filter(|direction| {
                self.default_node(*direction)
                    .is_some_and(|default_node| default_node.id == id)
            })
            .collect();
        self.nodes.remove(&id);
        self.streams.remove(&id);
        self.routes.remove(&id);
        self.enumerated_routes.remove(&id);
        self.device_kinds.remove(&id);
        self.clients.remove(&id);
        self.links.remove(&id);
        self.video_sources.remove(&id);
        removed_default
            .into_iter()
            .filter(|direction| self.default_node(*direction).is_none())
            .for_each(|direction| {
                tracing::warn!(
                    direction = direction.label(),
                    default = self.default_name(direction),
                    "audio: default device no longer resolves to a node"
                );
            });
    }

    fn report_missing_defaults(&self) {
        [DeviceFlow::Output, DeviceFlow::Input]
            .into_iter()
            .filter(|direction| {
                self.default_node(*direction).is_none() && self.node_count(*direction) > 0
            })
            .for_each(|direction| {
                tracing::warn!(
                    direction = direction.label(),
                    default = self.default_name(direction),
                    present = self.node_count(direction),
                    "audio: no published default matches a present node"
                );
            });
    }
}
