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
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        value_cells::LabeledValue,
    },
};
use sottomano_system_readings::network_connectivity::{
    modem_manager_mobile::{BearerAddress, Mobile},
    network_manager_proxies::LinkPhase,
};
use sottomano_toml_config::Config;

use super::mobile_modem::{MobileModemGroup, MobileModemInput, ModemIndicatorMessage};
use crate::network_menu::interface_address_sections::{AddressFamily, InterfaceAddressIndicator};

pub struct ModemAddress {
    pub family: AddressFamily,
}

impl ModemAddress {
    fn bearer_address<'modem>(&self, modem: &'modem Mobile) -> &'modem BearerAddress {
        match self.family {
            AddressFamily::Ipv4 => &modem.ipv4,
            AddressFamily::Ipv6 => &modem.ipv6,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModemAddressSection {
    Address,
}

pub fn modem_address_indicator(
    family: AddressFamily,
) -> IndexedIndicator<ModemAddress, ModemAddressSection, (), MobileModemGroup> {
    IndexedIndicator {
        node: ModemAddress { family },
        sections: BTreeMap::from([(
            ModemAddressSection::Address,
            SectionNode::<ModemAddress, MobileModemGroup>::listed(
                "Address",
                |node, input, _config, _clock| {
                    input
                        .discovery
                        .section(|_| match node.bearer_address(input.modem) {
                            BearerAddress::Assigned(address) => SectionBody::from(
                                dictionary_table([LabeledValue::new("Address", address.as_str())]),
                            ),
                            BearerAddress::Unassigned => SectionBody {
                                caption: Caption::Uncaptioned,
                                content: SectionContent::Paragraph("not reported".into()),
                            },
                        })
                },
            ),
        )]),
        press_states: PressStates::default(),
    }
}

impl Display for ModemAddress {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.family.title())
    }
}

impl IndicatorNode<MobileModemGroup> for ModemAddress {
    fn presence(&self, input: MobileModemInput<'_>) -> Presence {
        match (input.modem.link_state(), self.bearer_address(input.modem)) {
            (LinkPhase::Up, BearerAddress::Assigned(_)) => Presence::Listed,
            (LinkPhase::Up | LinkPhase::Switching | LinkPhase::Down, _) => Presence::Unlisted,
        }
    }

    fn icon<'node>(
        &'node self,
        _input: MobileModemInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ModemIndicatorMessage> {
        IconGlyph::from(
            InterfaceAddressIndicator {
                family: self.family,
            }
            .glyph(),
        )
        .view(config.theme.font.icon_size_px, text_color)
    }
}
