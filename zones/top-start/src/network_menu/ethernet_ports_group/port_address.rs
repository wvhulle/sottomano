use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, PanelItem,
    PanelNode, Presence,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::hover_card_body::{
        Caption, SectionBody, SectionContent, shown_hover_card::HoverCard,
    },
    indicator_group_identity::NodeName,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::network_connectivity::{
    ethernet_connection::PortLink, network_manager_proxies::LinkPhase,
};
use sottomano_toml_config::Config;

use super::ethernet_port::EthernetPortRowFromParent;
use crate::network_menu::interface_address_sections::{
    AddressFamily, InterfaceAddressIndicator, family_address_section, family_router_section,
};

pub struct PortAddress {
    pub family: AddressFamily,
    pub state: IndicatorState,
}

impl PortAddress {
    pub fn presence(row_input: EthernetPortRowFromParent<'_>) -> Presence {
        match row_input.port.link_state {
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
    type FromParent<'parent> = EthernetPortRowFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                PanelItem::new(self.icon_view(config)).view(&self.state, parent_state, config)
            }
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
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
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let row_input = from_parent;
        let family = self.family;
        let port_name = row_input.port.name.as_str();
        let sections = [
            row_input.port_detail_section(|port| {
                let PortLink::Up(link) = &port.link else {
                    return SectionBody {
                        caption: Caption::Uncaptioned,
                        content: SectionContent::Paragraph("the link is down".into()),
                    };
                };
                family_address_section(family, &link.ipv4, &link.ipv6)
            }),
            row_input.gateway_latencies.section(|latencies| {
                family_router_section(
                    latencies,
                    port_name,
                    family,
                    config.panel_menus.network.reachability.latency,
                )
            }),
        ];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
