use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::{
        hover_card_body::{
            Section, SectionBadge, SectionBody, dictionary_table,
            hover_card_source_delivery::HoverCard,
        },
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
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode, Presence,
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
    type FromParent<'parent> = &'parent MobileModemReadings;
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

impl CardedNode for ModemAddress {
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
        let readings = from_parent;
        let sections = 'sections: {
            let BearerAddress::Assigned(address) = self.family_address(readings) else {
                break 'sections Vec::new();
            };
            vec![Section {
                title: "Address",
                badge: SectionBadge::ShellBuilt,
                body: SectionBody::from(dictionary_table([LabeledValue::new(
                    "Address",
                    address.as_str(),
                )])),
            }]
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
