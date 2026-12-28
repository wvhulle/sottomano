use std::fmt;

use serde::{Deserialize, Serialize};

use super::{AudioGraph, AudioNode, NodePlacement};
use crate::{DeviceDescription, DeviceFlow, object_props::GlobalId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PortAvailability {
    Available,
    Unplugged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EnumeratedRoute {
    pub(crate) index: u32,
    pub(crate) route_devices: Vec<u32>,
    pub(crate) availability: PortAvailability,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct AudioNodeName(String);

impl fmt::Display for AudioNodeName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DefaultStanding {
    Default,
    Selectable,
    Unplugged,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DefaultCandidate {
    pub flow: DeviceFlow,
    pub description: DeviceDescription,
    pub node_name: AudioNodeName,
    pub standing: DefaultStanding,
}

impl AudioGraph {
    pub(crate) fn node_availability(&self, node: &AudioNode) -> PortAvailability {
        let NodePlacement::Routed(placement) = &node.placement else {
            return PortAvailability::Available;
        };
        let Some(device_routes) = self.enumerated_routes.get(&placement.device) else {
            return PortAvailability::Available;
        };
        if let Some(active_route) = self.active_route(node)
            && let Some(enumerated_active) = device_routes.get(&active_route.index)
        {
            return enumerated_active.availability;
        }
        let mut serving_availabilities = device_routes
            .values()
            .filter(|route| route.route_devices.contains(&placement.route_device))
            .map(|route| route.availability)
            .peekable();
        if serving_availabilities.peek().is_none()
            || serving_availabilities
                .any(|availability| availability == PortAvailability::Available)
        {
            PortAvailability::Available
        } else {
            PortAvailability::Unplugged
        }
    }

    #[must_use]
    pub fn default_candidates(&self) -> Vec<DefaultCandidate> {
        let default_nodes: Vec<GlobalId> = [DeviceFlow::Output, DeviceFlow::Input]
            .into_iter()
            .filter_map(|flow| self.default_node(flow))
            .map(|default_node| default_node.id)
            .collect();
        let mut candidates: Vec<DefaultCandidate> = self
            .nodes
            .iter()
            .map(|(id, node)| DefaultCandidate {
                flow: node.direction,
                description: node.description.clone(),
                node_name: AudioNodeName(node.name.clone()),
                standing: if default_nodes.contains(id) {
                    DefaultStanding::Default
                } else {
                    match self.node_availability(node) {
                        PortAvailability::Available => DefaultStanding::Selectable,
                        PortAvailability::Unplugged => DefaultStanding::Unplugged,
                    }
                },
            })
            .collect();
        candidates.sort();
        candidates
    }
}
