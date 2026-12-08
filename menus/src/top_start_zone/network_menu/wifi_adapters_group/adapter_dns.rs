use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::hover_card_body::{
        Caption, SectionBody, SectionContent, hover_card_source_delivery::HoverCard,
    },
    indicator_group_identity::NodeName,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::network_connectivity::{
    network_manager_proxies::LinkPhase, wifi_connection::AdapterAddressing,
};
use sottomano_toml_config::Config;

use super::wifi_adapter::WifiAdapterReadings;
use crate::{
    group_indicators::node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode, Presence,
    },
    top_start_zone::network_menu::interface_address_sections::{
        InterfaceDnsIndicator, dns_server_section,
    },
};

pub struct AdapterDns {
    pub state: IndicatorState,
}

impl AdapterDns {
    pub fn presence(&self, readings: &WifiAdapterReadings) -> Presence {
        match readings.adapter.link_state {
            LinkPhase::Up => Presence::Listed,
            LinkPhase::Switching | LinkPhase::Down => Presence::Unlisted,
        }
    }
}

impl PanelNode for AdapterDns {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent WifiAdapterReadings;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(InterfaceDnsIndicator::GLYPH)
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                PanelItem::new(icon_view(config)).view(&self.state, parent_state, config)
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

impl CardedNode for AdapterDns {
    fn name(&self) -> NodeName {
        NodeName::fixed(InterfaceDnsIndicator::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let readings = from_parent;
        let sections = {
            readings.adapter_detail_section(|details| {
                let AdapterAddressing::Addressed(addressing) = &details.addressing else {
                    return SectionBody {
                        caption: Caption::Uncaptioned,
                        content: SectionContent::Paragraph("the link is down".into()),
                    };
                };
                dns_server_section(&addressing.dns)
            })
        };
        self.gestures(config, from_parent).hover_card([sections])
    }
}
