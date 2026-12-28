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
        network_manager_proxies::LinkPhase,
        wifi_connection::{AdapterAddressing, WifiDetailsSource},
    },
};
use sottomano_toml_config::Config;

use super::wifi_adapter::{WifiAdapterGroup, WifiAdapterInput, WifiIndicatorMessage};
use crate::network_menu::interface_address_sections::{InterfaceDnsIndicator, dns_server_section};

pub struct AdapterDns {
    pub state: ChildState,
    pub sections: BTreeMap<AdapterDnsSection, SectionNode<AdapterDns>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AdapterDnsSection {
    Servers,
}

impl Default for AdapterDns {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                AdapterDnsSection::Servers,
                SectionNode::<AdapterDns>::listed(
                    WifiDetailsSource::NAME,
                    |_node, input, _config, _clock| {
                        input.adapter_detail_section(|details| {
                            let AdapterAddressing::Addressed(addressing) = &details.addressing
                            else {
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

impl Display for AdapterDns {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(InterfaceDnsIndicator::NAME)
    }
}

impl Index<AdapterDnsSection> for AdapterDns {
    type Output = SectionNode<AdapterDns>;

    fn index(&self, section: AdapterDnsSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for AdapterDns {
    type ChildKey = AdapterDnsSection;
    type Child = SectionNode<AdapterDns>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = WifiAdapterInput<'parent>;
    type Message = WifiIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = AdapterDnsSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<WifiAdapterGroup> for AdapterDns {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: WifiAdapterInput<'_>, _clock: Clock) -> Presence {
        match input.adapter.link_state {
            LinkPhase::Up => Presence::Listed,
            LinkPhase::Switching | LinkPhase::Down => Presence::Unlisted,
        }
    }

    fn icon<'node>(
        &'node self,
        _input: WifiAdapterInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, WifiIndicatorMessage> {
        IconGlyph::from(InterfaceDnsIndicator::GLYPH)
            .view(config.theme.font.icon_size_px, text_color)
    }
}
