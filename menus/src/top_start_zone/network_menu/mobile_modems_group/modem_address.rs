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

use super::mobile_modem::MobileModemReadings;
use crate::{
    group_indicators::node_tree::{
        HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, PanelItem,
        PanelNode, PlacedReading, Presence,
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
    type Input<'input> = PlacedReading<'input, MobileModemReadings>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, MobileModemReadings>,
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
        self.state.update(message)
    }
}

impl HoverCarded for ModemAddress {
    type CardInput<'input> = PlacedReading<'input, MobileModemReadings>;

    fn name(&self) -> NodeName {
        NodeName::fixed(self.family.title())
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = 'sections: {
            let BearerAddress::Assigned(address) = self.family_address(readings) else {
                break 'sections Vec::new();
            };
            vec![Section::new(
                "Address",
                dictionary_table([LabeledValue::new("Address", address.as_str())]),
            )]
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
