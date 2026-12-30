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
    pub state: ChildState,
    pub family: AddressFamily,
    pub sections: BTreeMap<ModemAddressSection, SectionNode<ModemAddress>>,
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

impl From<AddressFamily> for ModemAddress {
    fn from(family: AddressFamily) -> Self {
        Self {
            state: ChildState::default(),
            family,
            sections: BTreeMap::from([(
                ModemAddressSection::Address,
                SectionNode::<ModemAddress>::listed("Address", |node, input, _config, _clock| {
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
                }),
            )]),
        }
    }
}

impl Display for ModemAddress {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.family.title())
    }
}

impl Index<ModemAddressSection> for ModemAddress {
    type Output = SectionNode<ModemAddress>;

    fn index(&self, section: ModemAddressSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ModemAddress {
    type ChildKey = ModemAddressSection;
    type Child = SectionNode<ModemAddress>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = MobileModemInput<'parent>;
    type Message = ModemIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = ModemAddressSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<MobileModemGroup> for ModemAddress {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: MobileModemInput<'_>, _clock: Clock) -> Presence {
        match (input.modem.link_state(), self.bearer_address(input.modem)) {
            (LinkPhase::Up, BearerAddress::Assigned(_)) => Presence::Listed,
            (LinkPhase::Up | LinkPhase::Switching | LinkPhase::Down, _) => Presence::Unlisted,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        InterfaceAddressIndicator {
            family: self.family,
        }
        .glyph()
        .into()
    }

    fn icon<'node>(
        &'node self,
        _input: MobileModemInput<'node>,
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
