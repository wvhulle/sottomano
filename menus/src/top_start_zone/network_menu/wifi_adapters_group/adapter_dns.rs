use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock, glyph_icons::icon_glyph::IconGlyph,
    indicator_group_identity::NodeName, shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::network_connectivity::{
    network_manager_proxies::LinkPhase, wifi_connection::AdapterAddressing,
};
use sottomano_toml_config::Config;

use super::wifi_adapter::WifiAdapterReadings;
use crate::{
    group_indicators::node_tree::{
        HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, PanelItem,
        PanelNode, PlacedReading, Presence,
    },
    top_start_zone::network_menu::interface_address_sections::{
        InterfaceDnsIndicator, dns_server_sections,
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
    type Input<'input> = PlacedReading<'input, WifiAdapterReadings>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, WifiAdapterReadings>,
    ) -> Element<'node, NodeStateMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(InterfaceDnsIndicator::GLYPH)
                .view(config.theme.font.icon_size_px, text_color)
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config)).view(&self.state, config),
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

impl HoverCarded for AdapterDns {
    type CardInput<'input> = PlacedReading<'input, WifiAdapterReadings>;

    fn name(&self) -> NodeName {
        NodeName::fixed(InterfaceDnsIndicator::NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = 'sections: {
            readings.adapter_detail_sections(|details| {
                let AdapterAddressing::Addressed(addressing) = &details.addressing else {
                    return Vec::new();
                };
                dns_server_sections(&addressing.dns)
            })
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
