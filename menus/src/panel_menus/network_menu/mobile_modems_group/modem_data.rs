use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::network_connectivity::modem_manager_mobile::{
    BearerTraffic, Mobile, MobileModems,
};
use sottomano_toml_config::Config;

use super::{MobileModemsGroup, MobileModemsInteraction, MobileModemsMessage};
use crate::group_indicators::{
    indicator_drawing::NodeIcon,
    panel_node::{Held, Indicator, PanelNode, Presence},
};

pub struct ModemDataIndicator<'view> {
    pub modem: &'view Mobile,
}

impl ModemDataIndicator<'_> {
    pub fn hover_card(&self) -> Vec<Section> {
        let BearerTraffic::Counted { received, sent } = self.modem.traffic else {
            return vec![Section::new("Transferred", dictionary_table(Vec::new()))];
        };
        vec![Section::new(
            "Transferred",
            dictionary_table([
                LabeledValue::new("Received (RX)", Quantity::size(received)),
                LabeledValue::new("Sent (TX)", Quantity::size(sent)),
            ]),
        )]
    }
}

pub struct ModemData<'model> {
    pub mobile_modems: &'model MobileModemsGroup,
    pub modem: &'model Mobile,
}

impl<'model> PanelNode<'model> for ModemData<'model> {
    type Message = MobileModemsMessage;
    type Interaction = MobileModemsInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Mobile data")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::ArrowsDownUp(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.mobile_modems
            .mobile_modems
            .hover_card_with(ModemDataIndicator { modem: self.modem }.hover_card())
    }
}

impl<'model> Indicator<'model> for ModemData<'model> {
    type Reading = MobileModems;

    fn reading(&self) -> Held<'model, MobileModems> {
        Held::from(&self.mobile_modems.mobile_modems)
    }

    fn listed(&self, _modems: &'model MobileModems) -> Presence {
        if matches!(self.modem.traffic, BearerTraffic::Counted { .. }) {
            Presence::Listed
        } else {
            Presence::Unlisted
        }
    }
}
