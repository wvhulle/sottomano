use std::{
    collections::{BTreeMap, BTreeSet},
    iter::once,
    mem::take,
};

use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
};
use sottomano_system_readings::{
    SnapshotDelivery, network_connectivity::ethernet_connection::Ethernet,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use self::{
    ethernet_port::{EthernetPortGroup, EthernetPortMessage},
    port_link::port_marking,
};
use super::{discovery_freshness::DiscoveryFreshness, interface_group_titles::AttachmentTitles};
use crate::group_indicators::{
    node_tree::{
        BusLink, CascadeGroup, NodeAction, NodeCard, NodeFeed, NodePlace, NodeStateMessage,
        PanelNode, RestoredStates,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

pub mod ethernet_port;
mod port_address;
mod port_connection;
mod port_dns;
mod port_link;

pub const PORT_TITLES: AttachmentTitles = AttachmentTitles {
    built_in: "Ethernet",
    usb: "USB Ethernet",
};

pub struct EthernetPorts {
    pub discovery: SubscribedSnapshot<Ethernet>,
    pub ports: BTreeMap<String, EthernetPortGroup>,
    pub restored: RestoredStates,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum EthernetPortsMessage {
    Discovered(SnapshotDelivery<Ethernet>),
    Instance(String, EthernetPortMessage),
    Shared(NodeStateMessage),
}

impl Default for EthernetPorts {
    fn default() -> Self {
        Self {
            system_bus: BusLink::Disconnected,
            discovery: SubscribedSnapshot::default(),
            ports: BTreeMap::new(),
            restored: RestoredStates::Unrestored,
        }
    }
}

impl EthernetPorts {
    fn restored_instances(
        &mut self,
        restoring: impl Fn(&str) -> bool,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<EthernetPortsMessage> {
        let RestoredStates::Restored(stored) = &self.restored else {
            return NodeAction::None;
        };
        NodeAction::Batch(
            self.ports
                .iter_mut()
                .filter(|(port_name, _)| restoring(port_name))
                .map(|(port_name, port)| {
                    let port_name = port_name.clone();
                    port.update(
                        EthernetPortMessage::State(NodeStateMessage::Restore(stored.clone())),
                        config,
                        clock,
                    )
                    .map(move |message| EthernetPortsMessage::Instance(port_name.clone(), message))
                })
                .collect(),
        )
    }

    fn forwarded_to_instances(
        &mut self,
        shared: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<EthernetPortsMessage> {
        NodeAction::Batch(
            self.ports
                .iter_mut()
                .map(|(port_name, port)| {
                    let port_name = port_name.clone();
                    port.update(EthernetPortMessage::State(shared.clone()), config, clock)
                        .map(move |message| {
                            EthernetPortsMessage::Instance(port_name.clone(), message)
                        })
                })
                .collect(),
        )
    }

    fn reconcile(&mut self) {
        let Some(ethernet) = self.discovery.get() else {
            self.ports.clear();
            return;
        };
        let names = PORT_TITLES.group_titles(ethernet.ports.iter().map(|port| port.attachment));
        let freshness = DiscoveryFreshness::from(&self.discovery);
        let mut previous = take(&mut self.ports);
        self.ports = ethernet
            .ports
            .iter()
            .zip(names)
            .map(|(port, name)| {
                let group = match previous.remove(&port.name) {
                    Some(mut kept) => {
                        kept.name = name;
                        kept.readings.port = port.clone();
                        kept.readings.marking = port_marking(&ethernet.ports, port);
                        kept.readings.freshness = freshness;
                        kept
                    }
                    None => EthernetPortGroup::new(
                        name,
                        port.clone(),
                        port_marking(&ethernet.ports, port),
                        freshness,
                        self.system_bus.clone(),
                    ),
                };
                (port.name.clone(), group)
            })
            .collect();
    }

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<CascadeGroup<'node, EthernetPortsMessage>> {
        self.ports
            .iter()
            .map(|(port_name, instance)| {
                let instance_key = port_name.clone();
                CascadeGroup {
                    identity: instance.state.identity.clone(),
                    header: instance.view(config, clock, NodePlace::MenuHeader(layout)),
                    rows: instance.rows_view(config, clock, layout),
                }
                .map(move |message| EthernetPortsMessage::Instance(instance_key.clone(), message))
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        config: &Config,
        identity: &IndicatorGroupIdentity,
        row: &NodeName,
    ) -> NodeCard {
        self.ports
            .values()
            .find(|port| port.state.identity == *identity)
            .map_or_else(
                || NodeCard {
                    sections: Vec::new(),
                    press_actions: Vec::new(),
                },
                |port| port.card(config, row),
            )
    }
}

impl PanelNode for EthernetPorts {
    type Message = EthernetPortsMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, EthernetPortsMessage> {
        let instance_views = self.ports.iter().map(|(port_name, instance)| {
            instance
                .view(
                    config,
                    clock,
                    match place {
                        NodePlace::MenuRow(layout) => NodePlace::MenuHeader(layout),
                        NodePlace::MenuHeader(_) | NodePlace::PanelItem | NodePlace::Handle(_) => {
                            place
                        }
                    },
                )
                .map(move |message| EthernetPortsMessage::Instance(port_name.clone(), message))
        });
        match place {
            NodePlace::MenuRow(_) | NodePlace::MenuHeader(_) => {
                Column::with_children(instance_views).into()
            }
            NodePlace::PanelItem | NodePlace::Handle(_) => {
                Row::with_children(instance_views).into()
            }
        }
    }

    fn update(
        &mut self,
        message: EthernetPortsMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<EthernetPortsMessage> {
        match message {
            EthernetPortsMessage::Discovered(delivery) => {
                self.discovery.receive(delivery, clock);
                let kept_ports: BTreeSet<String> = self.ports.keys().cloned().collect();
                self.reconcile();
                self.restored_instances(|port_name| !kept_ports.contains(port_name), config, clock)
            }
            EthernetPortsMessage::Instance(port_name, message) => {
                let Some(port) = self.ports.get_mut(&port_name) else {
                    return NodeAction::None;
                };
                port.update(message, config, clock)
                    .map(move |message| EthernetPortsMessage::Instance(port_name.clone(), message))
            }
            EthernetPortsMessage::Shared(shared) => {
                self.system_bus.adopt(&shared);

                self.restored.update(&shared);
                self.forwarded_to_instances(&shared, config, clock)
            }
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<EthernetPortsMessage> {
        Subscription::batch(
            once(
                NodeFeed::on_bus::<Ethernet, _>(
                    &self.system_bus,
                    |bus, ()| bus,
                    EthernetPortsMessage::Discovered,
                )
                .subscription(),
            )
            .chain(self.ports.iter().map(|(port_name, port)| {
                port.subscription(config)
                    .with(port_name.clone())
                    .map(|(port_name, message)| EthernetPortsMessage::Instance(port_name, message))
            })),
        )
    }
}
