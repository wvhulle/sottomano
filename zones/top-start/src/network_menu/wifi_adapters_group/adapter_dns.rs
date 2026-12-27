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
        network_manager_proxies::LinkPhase,
        wifi_connection::{AdapterAddressing, WifiDetailsSource},
    },
};
use sottomano_toml_config::Config;

use super::wifi_adapter::{WifiAdapterGroup, WifiAdapterInput, WifiIndicatorMessage};
use crate::network_menu::interface_address_sections::{InterfaceDnsIndicator, dns_server_section};

pub struct AdapterDns;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AdapterDnsSection {
    Servers,
}

pub fn adapter_dns_indicator()
-> IndexedIndicator<AdapterDns, AdapterDnsSection, (), WifiAdapterGroup> {
    IndexedIndicator {
        node: AdapterDns,
        sections: BTreeMap::from([(
            AdapterDnsSection::Servers,
            SectionNode::<AdapterDns, WifiAdapterGroup>::listed(
                WifiDetailsSource::NAME,
                |_node, input, _config, _clock| {
                    input.adapter_detail_section(|details| {
                        let AdapterAddressing::Addressed(addressing) = &details.addressing else {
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

impl Display for AdapterDns {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(InterfaceDnsIndicator::NAME)
    }
}

impl IndicatorNode<WifiAdapterGroup> for AdapterDns {
    fn presence(&self, input: WifiAdapterInput<'_>) -> Presence {
        match input.adapter.link_state {
            LinkPhase::Up => Presence::Listed,
            LinkPhase::Switching | LinkPhase::Down => Presence::Unlisted,
        }
    }

    fn icon<'node>(
        &'node self,
        _input: WifiAdapterInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, WifiIndicatorMessage> {
        IconGlyph::from(InterfaceDnsIndicator::GLYPH)
            .view(config.theme.font.icon_size_px, text_color)
    }
}
