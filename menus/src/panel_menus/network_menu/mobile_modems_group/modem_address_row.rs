use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
};
use sottomano_system_readings::network_connectivity::{
    modem_manager_mobile::{BearerAddress, Mobile},
    network_manager_proxies::LinkPhase,
};

use super::{MobileModemNode, MobileModemsGroup};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        menu_routing::PanelMenusMessage,
        network_menu::interface_address_sections::{AddressFamily, InterfaceAddressIndicator},
    },
};

#[must_use]
pub fn modem_family_address(modem: &Mobile, family: AddressFamily) -> &BearerAddress {
    match family {
        AddressFamily::Ipv4 => &modem.ipv4,
        AddressFamily::Ipv6 => &modem.ipv6,
    }
}

impl MobileModemsGroup {
    pub(super) fn modem_address_rows<'view>(
        &'view self,
        modem: &'view Mobile,
    ) -> impl Iterator<Item = GroupIndicator<'view>> {
        [AddressFamily::Ipv4, AddressFamily::Ipv6]
            .into_iter()
            .filter(move |family| {
                modem.link_state() == LinkPhase::Up
                    && matches!(
                        modem_family_address(modem, *family),
                        BearerAddress::Assigned(_)
                    )
            })
            .map(move |family| {
                InterfaceAddressIndicator { family }
                    .indicator()
                    .with_hover_card(Box::new(move |_| {
                        self.modem_address_hover_card(modem, family)
                    }))
            })
    }

    fn modem_address_hover_card(&self, modem: &Mobile, family: AddressFamily) -> Vec<Section> {
        let BearerAddress::Assigned(address) = modem_family_address(modem, family) else {
            return Vec::new();
        };
        self.mobile_modems.hover_card_with(vec![Section::new(
            "Address",
            dictionary_table([LabeledValue::new("Address", address.as_str())]),
        )])
    }
}

pub struct ModemAddressRow<'model> {
    pub group: MobileModemNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for ModemAddressRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
