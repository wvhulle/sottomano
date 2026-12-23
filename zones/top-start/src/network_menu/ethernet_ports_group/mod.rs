use std::{
    collections::{BTreeMap, BTreeSet},
    iter::once,
    mem::take,
    sync::Arc,
};

use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode, RestoredStates,
};
use sottomano_surfaces::{
    background_runtime::{background_work::pushed_subscription, clock::Clock},
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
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
    Discovered(Result<Arc<Ethernet>, <EthernetSource as Source>::SourceError>),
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
                        (),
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
                    port.update(
                        EthernetPortMessage::State(shared.clone()),
                        config,
                        clock,
                        (),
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
    ) -> Vec<CascadeGroup<'node, EthernetPortsMessage>> {
        self.ports
            .iter()
            .map(|(port_name, instance)| {
                let instance_key = port_name.clone();
                CascadeGroup {
                    identity: instance.state.identity.clone(),
                    header: instance.view(
                        config,
                        clock,
                        DrawPlacement::MenuHeader(layout),
                        self.adapter_readings(gateways),
                        (),
                    ),
                    rows: instance.rows_view(
                        self.adapter_readings(gateways),
                        config,
                        clock,
                        layout,
                    ),
                }
                .map(move |message| EthernetPortsMessage::Instance(instance_key.clone(), message))
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        gateways: GatewayReadings<'_>,
        config: &Config,
        identity: &IndicatorGroupIdentity,
        row: &NodeName,
        clock: Clock,
    ) -> Option<HoverCard> {
        self.ports
            .values()
            .find(|port| port.state.identity == *identity)
            .and_then(|port| port.card(self.adapter_readings(gateways), config, row, clock))
    }
}

impl PanelNode for EthernetPorts {
    type Message = EthernetPortsMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = GatewayReadings<'parent>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        gateways: Self::ParentState<'node>,
    ) -> Element<'node, EthernetPortsMessage> {
        let instance_views = self.ports.iter().map(|(port_name, instance)| {
            instance
                .view(
                    config,
                    clock,
                    match placement {
                        DrawPlacement::MenuRow(layout) => DrawPlacement::MenuHeader(layout),
                        DrawPlacement::MenuHeader(_)
                        | DrawPlacement::PanelItem
                        | DrawPlacement::Handle(_) => placement,
                    },
                    self.adapter_readings(gateways),
                    (),
                )
                .map(move |message| EthernetPortsMessage::Instance(port_name.clone(), message))
        });
        match placement {
            DrawPlacement::MenuRow(_) | DrawPlacement::MenuHeader(_) => {
                Column::with_children(instance_views).into()
            }
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
                Row::with_children(instance_views).into()
            }
        }
    }

    fn update(
        &mut self,
        message: EthernetPortsMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<EthernetPortsMessage> {
        match message {
            EthernetPortsMessage::Discovered(delivery) => {
                self.discovery.receive_pushed(delivery);
                let kept_ports: BTreeSet<String> = self.ports.keys().cloned().collect();
                self.reconcile();
                self.restored_instances(|port_name| !kept_ports.contains(port_name), config, clock)
            }
            EthernetPortsMessage::Instance(port_name, message) => {
                let Some(port) = self.ports.get_mut(&port_name) else {
                    return NodeAction::None;
                };
                port.update(message, config, clock, ())
                    .map(move |message| EthernetPortsMessage::Instance(port_name.clone(), message))
            }
            EthernetPortsMessage::Shared(shared) => {
                self.system_bus.adopt(&shared);

                self.restored.update(&shared);
                self.forwarded_to_instances(&shared, config, clock)
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<EthernetPortsMessage> {
        Subscription::batch(
            once(
                self.system_bus
                    .subscription(|system_bus| pushed_subscription(EthernetSource { system_bus }))
                    .map(EthernetPortsMessage::Discovered),
            )
            .chain(self.ports.iter().map(|(port_name, port)| {
                port.subscription(config, ())
                    .with(port_name.clone())
                    .map(|(port_name, message)| EthernetPortsMessage::Instance(port_name, message))
            })),
        )
    }
}
