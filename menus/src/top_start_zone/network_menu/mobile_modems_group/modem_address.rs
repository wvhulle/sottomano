use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::network_connectivity::{
    modem_manager_mobile::BearerAddress, network_manager_proxies::LinkPhase,
};
use sottomano_toml_config::Config;

use super::mobile_modem::{MobileModemReadings, ModemRowInput};
use crate::{
    group_indicators::node_tree::{
        IndicatorState, NodeAction, NodePlace, NodeStateMessage, PanelItem, PanelNode, Presence,
    },
    top_start_zone::network_menu::interface_address_sections::{
        AddressFamily, InterfaceAddressIndicator,
    },
};

pub struct ModemAddress {
    pub family: AddressFamily,
    pub state: IndicatorState,
}

impl ModemAddress {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(self.family.title())
    }

    fn family_address<'readings>(
        &self,
        readings: &'readings MobileModemReadings,
    ) -> &'readings BearerAddress {
        match self.family {
            AddressFamily::Ipv4 => &readings.modem.ipv4,
            AddressFamily::Ipv6 => &readings.modem.ipv6,
        }
    }

    pub fn presence(&self, readings: &MobileModemReadings) -> Presence {
        match (readings.modem.link_state(), self.family_address(readings)) {
            (LinkPhase::Up, BearerAddress::Assigned(_)) => Presence::Listed,
            (LinkPhase::Up | LinkPhase::Switching | LinkPhase::Down, _) => Presence::Unlisted,
        }
    }

    pub fn sections(&self, readings: &MobileModemReadings) -> Vec<Section> {
        let BearerAddress::Assigned(address) = self.family_address(readings) else {
            return Vec::new();
        };
        vec![Section::new(
            "Address",
            dictionary_table([LabeledValue::new("Address", address.as_str())]),
        )]
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, NodeStateMessage> {
        IconGlyph::from(
            InterfaceAddressIndicator {
                family: self.family,
            }
            .glyph(),
        )
        .view(config.theme.font.icon_size_px, text_color)
    }
}

impl PanelNode for ModemAddress {
    type Message = NodeStateMessage;
    type Input<'input> = ModemRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: ModemRowInput<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => {
                PanelItem::new(self.icon_view(config)).view(&self.state, config)
            }
            NodePlace::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message).into()
    }
}
