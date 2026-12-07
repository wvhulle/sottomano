use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::hover_card_body::{Section, hover_card_source_delivery::HoverCard},
    indicator_group_identity::NodeName,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::network_connectivity::{
    ethernet_connection::PortLink, network_manager_proxies::LinkPhase,
};
use sottomano_toml_config::Config;

use super::ethernet_port::EthernetPortReadings;
use crate::{
    group_indicators::node_tree::{
        CardedNode, IndicatorState, NodeAction, NodePlace, NodeStateMessage, PanelItem, PanelNode,
        PlacedReading, Presence,
    },
    top_start_zone::network_menu::interface_address_sections::{
        AddressFamily, InterfaceAddressIndicator, family_address_sections, family_router_sections,
    },
};

pub struct PortAddress {
    pub family: AddressFamily,
    pub state: IndicatorState,
}

impl PortAddress {
    pub fn presence(&self, readings: &EthernetPortReadings) -> Presence {
        match readings.port.link_state {
            LinkPhase::Up => Presence::Listed,
            LinkPhase::Switching | LinkPhase::Down => Presence::Unlisted,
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

impl PanelNode for PortAddress {
    type Message = NodeStateMessage;
    type Input<'input> = PlacedReading<'input, EthernetPortReadings>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, EthernetPortReadings>,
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

impl CardedNode for PortAddress {
    fn name(&self) -> NodeName {
        NodeName::fixed(self.family.title())
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::Input<'node>,
    ) -> HoverCard {
        let readings = input.reading;
        let sections: Vec<Section> = {
            let family = self.family;
            let port_name = readings.port.name.as_str();
            readings
                .port_detail_sections(|port| {
                    let PortLink::Up(link) = &port.link else {
                        return Vec::new();
                    };
                    family_address_sections(family, &link.ipv4, &link.ipv6)
                })
                .into_iter()
                .chain(
                    readings
                        .gateway_latencies
                        .sections_described_by(|latencies| {
                            family_router_sections(latencies, port_name, family)
                        }),
                )
                .collect()
        };
        self.gestures(config, input).hover_card(sections)
    }
}
