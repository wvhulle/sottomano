use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::network_connectivity::{
    modem_manager_mobile::{BearerAddress, Mobile, MobileModems},
    network_manager_proxies::LinkPhase,
};
use sottomano_toml_config::Config;

use super::{MobileModemsGroup, MobileModemsInteraction, MobileModemsMessage};
use crate::{
    group_indicators::{
        indicator_drawing::NodeIcon,
        panel_node::{Held, Indicator, PanelNode, Presence},
    },
    panel_menus::network_menu::interface_address_sections::{
        AddressFamily, InterfaceAddressIndicator,
    },
};

#[must_use]
pub fn modem_family_address(modem: &Mobile, family: AddressFamily) -> &BearerAddress {
    match family {
        AddressFamily::Ipv4 => &modem.ipv4,
        AddressFamily::Ipv6 => &modem.ipv6,
    }
}

impl MobileModemsGroup {
    pub(super) fn modem_address_hover_card(
        &self,
        modem: &Mobile,
        family: AddressFamily,
    ) -> Vec<Section> {
        let BearerAddress::Assigned(address) = modem_family_address(modem, family) else {
            return Vec::new();
        };
        self.mobile_modems.hover_card_with(vec![Section::new(
            "Address",
            dictionary_table([LabeledValue::new("Address", address.as_str())]),
        )])
    }
}

pub struct ModemAddress<'model> {
    pub mobile_modems: &'model MobileModemsGroup,
    pub modem: &'model Mobile,
    pub family: AddressFamily,
}

impl<'model> PanelNode<'model> for ModemAddress<'model> {
    type Message = MobileModemsMessage;
    type Interaction = MobileModemsInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(self.family.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(
            InterfaceAddressIndicator {
                family: self.family,
            }
            .glyph()
            .into(),
        )
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.mobile_modems
            .modem_address_hover_card(self.modem, self.family)
    }
}

impl<'model> Indicator<'model> for ModemAddress<'model> {
    type Reading = MobileModems;

    fn reading(&self) -> Held<'model, MobileModems> {
        Held::from(&self.mobile_modems.mobile_modems)
    }

    fn listed(&self, _modems: &'model MobileModems) -> Presence {
        if self.modem.link_state() == LinkPhase::Up
            && matches!(
                modem_family_address(self.modem, self.family),
                BearerAddress::Assigned(_)
            )
        {
            Presence::Listed
        } else {
            Presence::Unlisted
        }
    }
}
