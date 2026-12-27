use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
};

use corredo::theming::text_color;
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    IndexedIndicator, IndicatorNode, IndicatorState, Presence, PressStates, SectionNode,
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

pub struct PortDns;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortDnsSection {
    Servers,
}

pub fn port_dns_indicator() -> IndexedIndicator<PortDns, PortDnsSection, (), EthernetPortGroup> {
    IndexedIndicator {
        node: PortDns,
        sections: BTreeMap::from([(
            PortDnsSection::Servers,
            SectionNode::<PortDns, EthernetPortGroup>::listed(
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
        press_states: PressStates::default(),
    }
}

impl Display for PortDns {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(InterfaceDnsIndicator::NAME)
    }
}

impl IndicatorNode<EthernetPortGroup> for PortDns {
    fn presence(&self, input: EthernetPortInput<'_>) -> Presence {
        match input.port.link_state {
            LinkPhase::Up => Presence::Listed,
            LinkPhase::Switching | LinkPhase::Down => Presence::Unlisted,
        }
    }

    fn icon<'node>(
        &'node self,
        _input: EthernetPortInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, EthernetIndicatorMessage> {
        IconGlyph::from(InterfaceDnsIndicator::GLYPH)
            .view(config.theme.font.icon_size_px, text_color)
    }
}
