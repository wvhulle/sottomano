use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock, glyph_icons::icon_glyph::IconGlyph,
    hover_cards::hover_card_body::Section, indicator_group_identity::NodeName,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::network_connectivity::{
    ethernet_connection::PortLink, network_manager_proxies::LinkPhase,
};
use sottomano_toml_config::Config;

use super::ethernet_port::{EthernetPortReadings, EthernetRowInput};
use crate::{
    group_indicators::node_tree::{
        IndicatorState, NodeAction, NodePlace, NodeStateMessage, PanelItem, PanelNode, Presence,
    },
    top_start_zone::network_menu::interface_address_sections::{
        InterfaceDnsIndicator, dns_server_sections,
    },
};

pub struct PortDns {
    pub state: IndicatorState,
}

impl PortDns {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(InterfaceDnsIndicator::NAME)
    }

    pub fn presence(&self, readings: &EthernetPortReadings) -> Presence {
        match readings.port.link_state {
            LinkPhase::Up => Presence::Listed,
            LinkPhase::Switching | LinkPhase::Down => Presence::Unlisted,
        }
    }

    pub fn sections(&self, readings: &EthernetPortReadings) -> Vec<Section> {
        readings.port_detail_sections(|port| {
            let PortLink::Up(link) = &port.link else {
                return Vec::new();
            };
            dns_server_sections(&link.dns)
        })
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, NodeStateMessage> {
        IconGlyph::from(InterfaceDnsIndicator::GLYPH)
            .view(config.theme.font.icon_size_px, text_color)
    }
}

impl PanelNode for PortDns {
    type Message = NodeStateMessage;
    type Input<'input> = EthernetRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: EthernetRowInput<'node>,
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
