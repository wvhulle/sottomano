use pipewire::spa::{param::ParamType, pod::Pod};

use super::{
    DeviceFlow, LevelRequest, LevelTarget,
    audio_graph::{AudioGraph, DefaultNode, Levels, NodePlacement, StreamFlow},
    level_pods::{level_property, pod_bytes, props_object, route_object},
    object_listeners::Proxies,
};
use crate::{
    MuteState,
    object_props::{GlobalId, ProcessId},
};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum LevelChange {
    Volumes(Vec<f32>),
    Mute(MuteState),
}

#[derive(Debug, Clone)]
enum LevelWrite {
    Node {
        node: GlobalId,
        change: LevelChange,
    },
    Route {
        device: GlobalId,
        route_index: u32,
        route_device: u32,
        change: LevelChange,
    },
}

#[derive(Debug, Clone)]
pub(crate) struct ResolvedLevelChange {
    writes: Vec<LevelWrite>,
    pub(crate) percent: i64,
}

struct Resolved {
    change: LevelChange,
    percent: i64,
}

fn resolve(levels: &Levels, level_request: LevelRequest) -> Option<Resolved> {
    let current = levels.percent();
    let channels = levels.channel_volumes.len();
    let uniform = |percent: i64| {
        (channels > 0).then(|| Resolved {
            change: LevelChange::Volumes(vec![cubic(percent); channels]),
            percent,
        })
    };
    match level_request {
        LevelRequest::SetVolume(percent) => uniform(percent.clamp(0, 100)),
        LevelRequest::AdjustVolume(delta) => uniform((current + delta).clamp(0, 100)),
        LevelRequest::ToggleMute => Some(Resolved {
            change: LevelChange::Mute(levels.mute_state.toggled()),
            percent: current,
        }),
    }
}

#[allow(clippy::cast_precision_loss)]
pub(crate) fn cubic(percent: i64) -> f32 {
    (percent as f32 / 100.0).powi(3)
}

impl AudioGraph {
    pub(crate) fn resolve_level_change(
        &self,
        level_target: LevelTarget,
        level_request: LevelRequest,
    ) -> Option<ResolvedLevelChange> {
        match level_target {
            LevelTarget::DefaultSink => {
                self.default_level_change(DeviceFlow::Output, level_request)
            }
            LevelTarget::DefaultSource => {
                self.default_level_change(DeviceFlow::Input, level_request)
            }
            LevelTarget::AppStreams(process) => {
                self.stream_level_change(process, StreamFlow::Playback, level_request)
            }
            LevelTarget::AppRecording(process) => {
                self.stream_level_change(process, StreamFlow::AudioRecording, level_request)
            }
        }
    }

    fn default_level_change(
        &self,
        direction: DeviceFlow,
        level_request: LevelRequest,
    ) -> Option<ResolvedLevelChange> {
        let DefaultNode { id, node } = self.default_node(direction)?;
        let resolved = resolve(self.effective_levels(node), level_request)?;
        let write = if let NodePlacement::Routed(placement) = &node.placement
            && let Some(route) = self.active_route(node)
        {
            LevelWrite::Route {
                device: placement.device,
                route_index: route.index,
                route_device: placement.route_device,
                change: resolved.change,
            }
        } else {
            LevelWrite::Node {
                node: id,
                change: resolved.change,
            }
        };
        Some(ResolvedLevelChange {
            writes: vec![write],
            percent: resolved.percent,
        })
    }

    fn stream_level_change(
        &self,
        process: ProcessId,
        flow: StreamFlow,
        level_request: LevelRequest,
    ) -> Option<ResolvedLevelChange> {
        let app_streams: Vec<_> = self
            .streams
            .iter()
            .filter(|(_, stream)| {
                stream.flow == flow && self.stream_process(stream) == Some(process)
            })
            .collect();
        let app_mute_state = if !app_streams.is_empty()
            && app_streams
                .iter()
                .all(|(_, stream)| stream.levels.mute_state == MuteState::Muted)
        {
            MuteState::Muted
        } else {
            MuteState::Audible
        };
        let resolved_streams: Vec<(GlobalId, Resolved)> = app_streams
            .iter()
            .filter_map(|(id, stream)| {
                let resolved = match level_request {
                    LevelRequest::ToggleMute => Resolved {
                        change: LevelChange::Mute(app_mute_state.toggled()),
                        percent: stream.levels.percent(),
                    },
                    LevelRequest::SetVolume(_) | LevelRequest::AdjustVolume(_) => {
                        resolve(&stream.levels, level_request)?
                    }
                };
                Some((**id, resolved))
            })
            .collect();
        let percent = resolved_streams.last()?.1.percent;
        Some(ResolvedLevelChange {
            writes: resolved_streams
                .into_iter()
                .map(|(node, resolved)| LevelWrite::Node {
                    node,
                    change: resolved.change,
                })
                .collect(),
            percent,
        })
    }
}

pub(crate) fn write_levels(proxies: &Proxies, resolved_change: &ResolvedLevelChange) {
    resolved_change
        .writes
        .iter()
        .for_each(|level_write| match level_write {
            LevelWrite::Route {
                device,
                route_index,
                route_device,
                change,
            } => {
                let Some(device_proxy) = proxies.devices.get(device) else {
                    return;
                };
                let Some(bytes) = pod_bytes(&route_object(*route_index, *route_device, change))
                else {
                    return;
                };
                if let Some(pod) = Pod::from_bytes(&bytes) {
                    device_proxy.proxy.set_param(ParamType::Route, 0, pod);
                }
            }
            LevelWrite::Node { node, change } => {
                let Some(node_proxy) = proxies.nodes.get(node) else {
                    return;
                };
                let Some(bytes) = pod_bytes(&props_object(vec![level_property(change)])) else {
                    return;
                };
                if let Some(pod) = Pod::from_bytes(&bytes) {
                    node_proxy.proxy.set_param(ParamType::Props, 0, pod);
                }
            }
        });
}
