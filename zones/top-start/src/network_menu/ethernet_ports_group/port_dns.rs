use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, Presence, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::hover_card_body::{Caption, SectionBody, SectionContent},
};
use sottomano_system_readings::{
    Source,
    network_connectivity::{
        ethernet_connection::{EthernetDetailsSource, PortLink},
        network_manager_proxies::LinkPhase,
    },
};
use sottomano_toml_config::Config;

use super::ethernet_port::{EthernetIndicatorMessage, EthernetPortGroup, EthernetPortInput};
use crate::network_menu::interface_address_sections::{InterfaceDnsIndicator, dns_server_section};

pub struct PortDns {
    pub state: ChildState,
    pub sections: BTreeMap<PortDnsSection, SectionNode<PortDns>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortDnsSection {
    Servers,
}

impl Default for PortDns {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                PortDnsSection::Servers,
                SectionNode::<PortDns>::listed(
                    EthernetDetailsSource::NAME,
                    |_node, input, _config, _clock| {
                        input.port_detail_section(|details| {
                            let PortLink::Up(addressing) = &details.link else {
                                return SectionBody {
                                    caption: Caption::Uncaptioned,
                                    content: SectionContent::Paragraph("the link is down".into()),
                                };
                            };
                            dns_server_section(&addressing.dns)
                        })
                    },
                ),
            )]),
        }
    }
}

impl Display for PortDns {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(InterfaceDnsIndicator::NAME)
    }
}

impl Index<PortDnsSection> for PortDns {
    type Output = SectionNode<PortDns>;

    fn index(&self, section: PortDnsSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for PortDns {
    type ChildKey = PortDnsSection;
    type Child = SectionNode<PortDns>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = EthernetPortInput<'parent>;
    type Message = EthernetIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = PortDnsSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<EthernetPortGroup> for PortDns {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: EthernetPortInput<'_>, _clock: Clock) -> Presence {
        match input.port.link_state {
            LinkPhase::Up => Presence::Listed,
            LinkPhase::Switching | LinkPhase::Down => Presence::Unlisted,
        }
    }

    fn icon<'node>(
        &'node self,
        _input: EthernetPortInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, EthernetIndicatorMessage> {
        IconGlyph::from(InterfaceDnsIndicator::GLYPH)
            .view(config.theme.font.icon_size_px, text_color)
    }
}
