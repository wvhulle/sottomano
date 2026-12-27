use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::{self, Display, Formatter},
    iter::once,
    mem::take,
    ops::Index,
};

use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, RestoredStates,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    menu_handles::node_key::NodeKey,
};
use sottomano_system_readings::{
    Source,
    network_connectivity::ethernet_connection::{Ethernet, EthernetSource},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use self::{
    ethernet_port::{EthernetPortGroup, EthernetPortMessage, EthernetPortReadings},
    port_link::port_marking,
};
use super::{
    interface_address_sections::GatewayReadings, interface_group_titles::AttachmentTitles,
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
    pub discovery: LatestSourceValue<EthernetSource>,
    pub ports: BTreeMap<String, EthernetPortGroup>,
    pub restored: RestoredStates,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum EthernetPortsMessage {
    Discovered(Result<Ethernet, <EthernetSource as Source>::SourceError>),
    Instance(String, EthernetPortMessage),
    Shared(NodeStateMessage),
}

impl Default for EthernetPorts {
    fn default() -> Self {
        Self {
            system_bus: BusLink::Connecting,
            discovery: LatestSourceValue::default(),
            ports: BTreeMap::new(),
            restored: RestoredStates::Unrestored,
        }
    }
}

impl EthernetPorts {
    fn restored_instances(
        &mut self,
        restoring: impl Fn(&str) -> bool,
        gateways: GatewayReadings<'_>,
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
                        EthernetPortReadings {
                            discovery: &self.discovery,
                            gateways,
                        },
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
        gateways: GatewayReadings<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<EthernetPortsMessage> {
        NodeAction::Batch(
            self.ports
                .iter_mut()
                .map(|(port_name, port)| {
                    let port_name = port_name.clone();
                    port.update(
                        EthernetPortMessage::State(shared.clone()),
                        EthernetPortReadings {
                            discovery: &self.discovery,
                            gateways,
                        },
                        config,
                        clock,
                    )
                    .map(move |message| EthernetPortsMessage::Instance(port_name.clone(), message))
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
        let mut previous = take(&mut self.ports);
        self.ports = ethernet
            .ports
            .iter()
            .zip(names)
            .map(|(port, name)| {
                let group = match previous.remove(&port.name) {
                    Some(mut kept) => {
                        kept.name = name;
                        kept.port = port.clone();
                        kept.marking = port_marking(&ethernet.ports, port);
                        kept
                    }
                    None => EthernetPortGroup::new(
                        name,
                        port.clone(),
                        port_marking(&ethernet.ports, port),
                        &self.system_bus,
                    ),
                };
                (port.name.clone(), group)
            })
            .collect();
    }

    fn adapter_readings<'node>(
        &'node self,
        gateways: GatewayReadings<'node>,
    ) -> EthernetPortReadings<'node> {
        EthernetPortReadings {
            discovery: &self.discovery,
            gateways,
        }
    }

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        gateways: GatewayReadings<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, EthernetPortsMessage>> {
        self.ports
            .iter()
            .map(|(port_name, instance)| {
                let instance_key = port_name.clone();
                CascadeGroup::with_rows_when_open(
                    instance.state.key.clone(),
                    instance.view(
                        config,
                        clock,
                        DrawPlacement::GroupRow(layout),
                        self.adapter_readings(gateways),
                    ),
                    open_submenus,
                    || instance.rows_view(self.adapter_readings(gateways), config, clock, layout),
                )
                .map(move |message| EthernetPortsMessage::Instance(instance_key.clone(), message))
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        gateways: GatewayReadings<'_>,
        group_key: &IndicatorGroupKey,
        row: &NodeName,
        config: &Config,
        clock: Clock,
    ) -> CardOffer {
        match self
            .ports
            .values()
            .find(|port| port.state.key == *group_key)
        {
            Some(port) => port.card(self.adapter_readings(gateways), row, config, clock),
            None => CardOffer::NoCard,
        }
    }
}

impl Index<String> for EthernetPorts {
    type Output = EthernetPortGroup;

    fn index(&self, instance_key: String) -> &Self::Output {
        &self.ports[&instance_key]
    }
}

impl Display for EthernetPorts {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::EthernetPorts.title())
    }
}

impl PanelNode for EthernetPorts {
    type ChildKey = String;
    type Child = EthernetPortGroup;
    type ChildMessage = EthernetPortMessage;
    type ChildInput<'parent> = EthernetPortReadings<'parent>;
    type Message = EthernetPortsMessage;

    fn child_keys(&self) -> impl Iterator<Item = String> {
        self.ports.keys().cloned()
    }
}

impl EthernetPorts {
    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        gateways: GatewayReadings<'node>,
    ) -> Element<'node, EthernetPortsMessage> {
        let instance_views = self.ports.iter().map(|(port_name, instance)| {
            instance
                .view(
                    config,
                    clock,
                    match placement {
                        DrawPlacement::IndicatorRow(layout) => DrawPlacement::GroupRow(layout),
                        DrawPlacement::GroupRow(_)
                        | DrawPlacement::PanelItem
                        | DrawPlacement::Handle(_) => placement,
                    },
                    self.adapter_readings(gateways),
                )
                .map(move |message| EthernetPortsMessage::Instance(port_name.clone(), message))
        });
        match placement {
            DrawPlacement::IndicatorRow(_) | DrawPlacement::GroupRow(_) => {
                Column::with_children(instance_views).into()
            }
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
                Row::with_children(instance_views).into()
            }
        }
    }

    pub fn update(
        &mut self,
        message: EthernetPortsMessage,
        gateways: GatewayReadings<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<EthernetPortsMessage> {
        match message {
            EthernetPortsMessage::Discovered(delivery) => {
                self.discovery.receive(delivery, clock);
                let kept_ports: BTreeSet<String> = self.ports.keys().cloned().collect();
                self.reconcile();
                self.restored_instances(
                    |port_name| !kept_ports.contains(port_name),
                    gateways,
                    config,
                    clock,
                )
            }
            EthernetPortsMessage::Instance(port_name, message) => {
                let Some(port) = self.ports.get_mut(&port_name) else {
                    return NodeAction::None;
                };
                port.update(
                    message,
                    EthernetPortReadings {
                        discovery: &self.discovery,
                        gateways,
                    },
                    config,
                    clock,
                )
                .map(move |message| EthernetPortsMessage::Instance(port_name.clone(), message))
            }
            EthernetPortsMessage::Shared(shared) => {
                self.system_bus.adopt(&shared);

                self.restored.update(&shared);
                self.forwarded_to_instances(&shared, gateways, config, clock)
            }
        }
    }

    pub fn subscription(&self) -> Subscription<EthernetPortsMessage> {
        Subscription::batch(
            once(
                self.system_bus
                    .subscription(|system_bus| source_subscription(EthernetSource { system_bus }))
                    .map(EthernetPortsMessage::Discovered),
            )
            .chain(self.ports.iter().map(|(port_name, port)| {
                port.subscription()
                    .with(port_name.clone())
                    .map(|(port_name, message)| EthernetPortsMessage::Instance(port_name, message))
            })),
        )
    }
}
