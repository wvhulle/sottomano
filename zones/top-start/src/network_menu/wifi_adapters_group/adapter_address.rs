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
    network_manager_proxies::LinkPhase, wifi_connection::AdapterAddressing,
};
use sottomano_toml_config::Config;

use super::wifi_adapter::WifiAdapterRowFromParent;
use crate::network_menu::interface_address_sections::{
    AddressFamily, InterfaceAddressIndicator, family_address_section, family_router_section,
};

pub struct AdapterAddress {
    pub family: AddressFamily,
    pub state: IndicatorState,
}

impl AdapterAddress {
    pub fn presence(row_input: WifiAdapterRowFromParent<'_>) -> Presence {
        match row_input.adapter.link_state {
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

impl PanelNode for AdapterAddress {
    type Message = NodeStateMessage;
    type FromParent<'parent> = WifiAdapterRowFromParent<'parent>;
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

impl CardedNode for AdapterAddress {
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
        let device = row_input.adapter.device.as_str();
        let sections = [
            row_input.adapter_detail_section(|details| {
                let AdapterAddressing::Addressed(addressing) = &details.addressing else {
                    return SectionBody {
                        caption: Caption::Uncaptioned,
                        content: SectionContent::Paragraph("the link is down".into()),
                    };
                };
                family_address_section(family, &addressing.ipv4, &addressing.ipv6)
            }),
            row_input.gateway_latencies.section(|latencies| {
                family_router_section(
                    latencies,
                    device,
                    family,
                    config.panel_menus.network.reachability.latency,
                )
            }),
        ];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
