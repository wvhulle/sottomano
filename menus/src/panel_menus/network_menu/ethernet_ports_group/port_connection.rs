use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    SnapshotSource,
    network_connectivity::{
        ethernet_connection::{ConnectionProfile, Link, PortLink, PortState},
        network_manager_proxies::LinkPhase,
    },
};
use sottomano_toml_config::Config;

use super::{
    EthernetPortsGroup, EthernetPortsInteraction, EthernetPortsMessage, details_card_sources,
};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::NodeIcon,
        panel_node::{ErasedNode, Held, Indicator, PanelNode, Press, SharedSource},
    },
    panel_menus::network_menu::{
        ethernet_ports_group::{Ethernet, EthernetDetails},
        interface_address_sections::link_stats_section,
    },
};
pub struct PortConnectionSwitch<'view> {
    pub port_state: &'view PortState,
}

impl PortConnectionSwitch<'_> {
    #[must_use]
    pub fn press_does(&self) -> &'static str {
        if self.port_state.link_state == LinkPhase::Up {
            "disconnect this Ethernet port"
        } else {
            "connect this Ethernet port"
        }
    }
}

impl PortConnectionSwitch<'_> {
    #[must_use]
    pub fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Port",
            dictionary_table([
                LabeledValue::new("Port", self.port_state.name.as_str()),
                LabeledValue::new("Connection", self.port_state.link_state.label()),
            ]),
        )]
    }
}

pub fn link_detail_sections(link: &Link) -> Vec<Section> {
    let mut sections = Vec::new();
    if let ConnectionProfile::Named(profile) = &link.connection {
        sections.push(Section::new(
            "Profile",
            dictionary_table([LabeledValue::new("Network Profile", profile.as_str())]),
        ));
    }
    sections.push(link_stats_section(
        "Link",
        "Link Speed",
        link.speed,
        link.mtu,
        link.fault_counters,
    ));
    sections
}

pub struct PortConnection<'model> {
    pub ethernet_ports: &'model EthernetPortsGroup,
    pub port_state: &'model PortState,
}

impl<'model> PanelNode<'model> for PortConnection<'model> {
    type Message = EthernetPortsMessage;
    type Interaction = EthernetPortsInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed("Connection")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(if self.port_state.link_state == LinkPhase::Up {
            Phosphor::ToggleRight(Weight::Regular).into()
        } else {
            Phosphor::ToggleLeft(Weight::Regular).into()
        })
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let link_details =
            self.ethernet_ports
                .port_detail_sections(&self.port_state.name, |port| {
                    let PortLink::Up(link) = &port.link else {
                        return Vec::new();
                    };
                    link_detail_sections(link)
                });
        self.ethernet_ports
            .ethernet
            .hover_card_with(
                PortConnectionSwitch {
                    port_state: self.port_state,
                }
                .hover_card(),
            )
            .into_iter()
            .chain(link_details)
            .map(ErasedNode::from)
            .chain([SharedSource::listed(
                EthernetDetails::NAME,
                details_card_sources,
            )])
            .collect()
    }
}

impl<'model> Indicator<'model> for PortConnection<'model> {
    type Reading = Ethernet;

    fn reading(&self) -> Held<'model, Ethernet> {
        Held::from(&self.ethernet_ports.ethernet)
    }

    fn alert(
        &self,
        _ethernet: &'model Ethernet,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new("Connection", StatusLook::from(self.port_state.link_state))
    }

    fn pressed(
        &self,
        _ethernet: &'model Ethernet,
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, Self::Interaction> {
        match gesture {
            MouseGesture::LeftClick => Press::Switches {
                position: self.port_state.link_state.into(),
                does: PortConnectionSwitch {
                    port_state: self.port_state,
                }
                .press_does(),
                interaction: EthernetPortsInteraction::TogglePort(self.port_state.name.clone()),
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }
}
