use iced::Element;
use sottomano_surfaces::hover_cards::hover_card_body::hover_card_source_delivery::HoverCard;
use sottomano_system_readings::SnapshotSource;

use self::{
    port_address_row::PortAddressRow, port_connection_row::PortConnectionRow,
    port_dns_row::PortDnsRow, port_link_row::PortLinkRow,
};
use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
            source_node::SourceNode,
        },
    },
    group_menus::group_menu_state::GroupMenuState,
};

mod port_address_row;
mod port_connection_row;
mod port_dns_row;
mod port_link_row;

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{
            logged_failure_task, own_bus_snapshot_subscription, snapshot_subscription,
        },
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::Section,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_system_commands::network_connectivity::network_manager_activations::toggle_ethernet_port;
use sottomano_system_readings::{
    SnapshotDelivery,
    network_connectivity::{
        ethernet_connection::{Ethernet, EthernetDetails, Port, PortState},
        icmp_gateway_latency::GatewayLatencies,
    },
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
};
use sottomano_toml_config::Config;

use self::port_link_row::PortMarking;
use crate::{
    group_indicators::subscribed_snapshot::SubscribedSnapshot,
    panel_menus::{
        menu_routing::PanelMenusMessage, network_menu::interface_group_titles::AttachmentTitles,
    },
};

pub const PORT_TITLES: AttachmentTitles = AttachmentTitles {
    built_in: "Ethernet",
    usb: "USB Ethernet",
};

#[derive(Debug)]
pub enum EthernetPortsMessage {
    Snapshot(SnapshotDelivery<Ethernet>),
    DetailsFetched(SnapshotDelivery<EthernetDetails>),
    GatewayLatencies(SnapshotDelivery<GatewayLatencies>),
}

#[derive(Debug, Clone)]
pub enum EthernetPortsInteraction {
    TogglePort(String),
}

#[derive(Default)]
pub struct EthernetPortsGroup {
    ethernet: SubscribedSnapshot<Ethernet>,
    ethernet_details: SubscribedSnapshot<EthernetDetails>,
    gateway_latencies: SubscribedSnapshot<GatewayLatencies>,
}

pub(super) fn details_card_sources(_: &Config) -> Subscription<PanelMenusMessage> {
    own_bus_snapshot_subscription::<EthernetDetails, ()>((), |buses, ()| buses)
        .map(EthernetPortsMessage::DetailsFetched)
        .map(PanelMenusMessage::from)
}

impl EthernetPortsGroup {
    pub fn subscription(&self, buses: &DesktopBuses) -> Subscription<EthernetPortsMessage> {
        snapshot_subscription::<Ethernet>(buses.clone()).map(EthernetPortsMessage::Snapshot)
    }

    pub fn update(
        &mut self,
        message: EthernetPortsMessage,
        clock: Clock,
    ) -> Task<EthernetPortsMessage> {
        match message {
            EthernetPortsMessage::Snapshot(delivery) => {
                self.ethernet.receive(delivery, clock);
            }
            EthernetPortsMessage::DetailsFetched(fetched) => {
                self.ethernet_details.receive(fetched, clock);
            }
            EthernetPortsMessage::GatewayLatencies(delivery) => {
                self.gateway_latencies.receive(delivery, clock);
            }
        }
        Task::none()
    }

    pub fn interact(
        &mut self,
        interaction: EthernetPortsInteraction,
    ) -> Task<EthernetPortsMessage> {
        match interaction {
            EthernetPortsInteraction::TogglePort(port_name) => {
                logged_failure_task(format!("toggle Ethernet port {port_name}"), async move {
                    toggle_ethernet_port(&port_name).await
                })
            }
        }
    }

    fn port_marking(&self, port_state: &PortState) -> PortMarking {
        let Some(ethernet) = self.ethernet.get() else {
            return PortMarking::UniqueAttachment;
        };
        let same_attachment: Vec<&PortState> = ethernet
            .ports
            .iter()
            .filter(|sibling| sibling.attachment == port_state.attachment)
            .collect();
        if same_attachment.len() < 2 {
            return PortMarking::UniqueAttachment;
        }
        same_attachment
            .iter()
            .position(|sibling| sibling.name == port_state.name)
            .map(|position| {
                u8::try_from(position + 1).expect("fewer than 255 ports share an attachment")
            })
            .map_or(PortMarking::UniqueAttachment, |ordinal| {
                PortMarking::SharedAttachment { ordinal }
            })
    }

    fn port_detail_sections(
        &self,
        port_name: &str,
        describe_port: impl Fn(&Port) -> Vec<Section>,
    ) -> Vec<Section> {
        self.ethernet_details.sections_described_by(|details| {
            details
                .ports
                .iter()
                .find(|port| port.name == port_name)
                .map(&describe_port)
                .unwrap_or_default()
        })
    }
}

#[derive(Clone, Copy)]
pub struct EthernetPortNode<'model> {
    pub ethernet_ports: &'model EthernetPortsGroup,
    pub ethernet: &'model Ethernet,
    pub port_state: &'model PortState,
    pub position: usize,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> EthernetPortNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::durable(
            IndicatorGroupFamily::EthernetPorts,
            self.port_state.name.clone(),
        )
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        PORT_TITLES
            .group_titles(
                self.ethernet
                    .ports
                    .iter()
                    .map(|port_state| port_state.attachment),
            )
            .into_iter()
            .nth(self.position)
            .expect("every listed Ethernet port has a group title")
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::instance(
            self.identity(),
            self.title(),
            self.ethernet_ports
                .port_link_row(self.port_state)
                .with_headline_glyph(Phosphor::ShareNetwork(Weight::Regular).into()),
        )
    }
}

impl<'model> PanelNode<'model> for EthernetPortNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let ethernet_ports = self.ethernet_ports;
        let port_state = self.port_state;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        [ethernet_ports.port_link_row(port_state)]
            .into_iter()
            .map(|indicator| Box::new(PortLinkRow { group, indicator }) as BoxedNode<'model>)
            .chain(
                [ethernet_ports
                    .port_connection_row(port_state)
                    .with_section_source::<EthernetDetails>(details_card_sources)]
                .into_iter()
                .map(|indicator| {
                    Box::new(PortConnectionRow { group, indicator }) as BoxedNode<'model>
                }),
            )
            .chain(
                ethernet_ports
                    .port_address_rows(port_state)
                    .into_iter()
                    .map(|port_item| {
                        port_item.with_section_source::<EthernetDetails>(details_card_sources)
                    })
                    .into_iter()
                    .map(|indicator| {
                        Box::new(PortAddressRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                ethernet_ports
                    .port_dns_rows(port_state)
                    .into_iter()
                    .map(|port_item| {
                        port_item.with_section_source::<EthernetDetails>(details_card_sources)
                    })
                    .into_iter()
                    .map(|indicator| {
                        Box::new(PortDnsRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain([Box::new(SourceNode {
                key: NodeKey::Source {
                    owner: Box::new(self.key()),
                    source: GatewayLatencies::NAME,
                },
                liveness: Liveness::Pinned,
                subscribe: || {
                    own_bus_snapshot_subscription::<GatewayLatencies, ()>((), |buses, ()| buses)
                        .map(EthernetPortsMessage::GatewayLatencies)
                        .map(PanelMenusMessage::from)
                },
            }) as BoxedNode<'model>])
            .chain(headline_card_sources)
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}

impl EthernetPortsGroup {
    pub fn group_nodes<'model>(
        &'model self,
        config: &'model Config,
        node_states: &'model GroupMenuState,
    ) -> Vec<BoxedNode<'model>> {
        let Some(ethernet) = self.ethernet.get() else {
            return Vec::new();
        };
        ethernet
            .ports
            .iter()
            .enumerate()
            .map(|(position, port_state)| {
                Box::new(EthernetPortNode {
                    ethernet_ports: self,
                    ethernet,
                    port_state,
                    position,
                    config,
                    node_states,
                }) as BoxedNode<'model>
            })
            .collect()
    }
}
