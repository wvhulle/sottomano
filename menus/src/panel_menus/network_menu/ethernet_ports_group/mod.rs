use sottomano_system_readings::SnapshotSource;

use self::{
    port_address::PortAddress, port_connection::PortConnection, port_dns::PortDns,
    port_link::EthernetPortLink,
};
use super::interface_address_sections::AddressFamily;
use crate::group_indicators::{
    indicator_drawing::NodeIcon,
    panel_node::{
        ErasedGroup, ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode, SharedSource,
    },
};

mod port_address;
mod port_connection;
mod port_dns;
mod port_link;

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
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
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

use self::port_link::PortMarking;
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

pub(super) fn details_card_sources() -> Subscription<PanelMenusMessage> {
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

    pub(super) fn port_marking(&self, port_state: &PortState) -> PortMarking {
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

    pub(super) fn port_detail_sections(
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

pub struct EthernetPort<'model> {
    pub ethernet_ports: &'model EthernetPortsGroup,
    pub ethernet: &'model Ethernet,
    pub port_state: &'model PortState,
    pub position: usize,
}

impl<'model> PanelNode<'model> for EthernetPort<'model> {
    type Message = EthernetPortsMessage;
    type Interaction = EthernetPortsInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        PORT_TITLES
            .group_titles(
                self.ethernet
                    .ports
                    .iter()
                    .map(|port_state| port_state.attachment),
            )
            .swap_remove(self.position)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::ShareNetwork(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let ethernet_ports = self.ethernet_ports;
        let port_state = self.port_state;
        vec![
            ErasedIndicator(EthernetPortLink {
                ethernet_ports,
                port_state,
            })
            .into(),
            ErasedIndicator(PortConnection {
                ethernet_ports,
                port_state,
            })
            .into(),
            ErasedIndicator(PortAddress {
                ethernet_ports,
                port_state,
                family: AddressFamily::Ipv4,
            })
            .into(),
            ErasedIndicator(PortAddress {
                ethernet_ports,
                port_state,
                family: AddressFamily::Ipv6,
            })
            .into(),
            ErasedIndicator(PortDns {
                ethernet_ports,
                port_state,
            })
            .into(),
            SharedSource::listed(GatewayLatencies::NAME, gateway_latency_sources),
        ]
    }
}

impl<'model> IndicatorGroup<'model> for EthernetPort<'model> {
    type Headline = ErasedIndicator<EthernetPortLink<'model>>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::durable(
            IndicatorGroupFamily::EthernetPorts,
            self.port_state.name.clone(),
        )
    }

    fn headline(&self) -> ErasedIndicator<EthernetPortLink<'model>> {
        ErasedIndicator(EthernetPortLink {
            ethernet_ports: self.ethernet_ports,
            port_state: self.port_state,
        })
    }
}

fn gateway_latency_sources() -> Subscription<PanelMenusMessage> {
    own_bus_snapshot_subscription::<GatewayLatencies, ()>((), |buses, ()| buses)
        .map(EthernetPortsMessage::GatewayLatencies)
        .map(PanelMenusMessage::from)
}

impl EthernetPortsGroup {
    #[must_use]
    pub fn group_nodes(&self) -> Vec<ErasedNode<'_>> {
        let Some(ethernet) = self.ethernet.get() else {
            return Vec::new();
        };
        ethernet
            .ports
            .iter()
            .enumerate()
            .map(|(position, port_state)| {
                ErasedGroup(EthernetPort {
                    ethernet_ports: self,
                    ethernet,
                    port_state,
                    position,
                })
                .into()
            })
            .collect()
    }
}
