use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::network_connectivity::modem_manager_mobile::{
    BearerTraffic, Mobile,
};

use super::{MobileModemNode, MobileModemsGroup};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};
pub struct ModemDataIndicator<'view> {
    pub modem: &'view Mobile,
}

impl<'view> ModemDataIndicator<'view> {
    pub fn indicator(self) -> GroupIndicator<'view> {
        GroupIndicator::glyph_only(
            "Mobile data",
            Phosphor::ArrowsDownUp(Weight::Regular).into(),
        )
        .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    pub fn hover_card(&self) -> Vec<Section> {
        let BearerTraffic::Counted { received, sent } = self.modem.traffic else {
            return vec![Section::new("Transferred", dictionary_table(Vec::new()))];
        };
        vec![Section::new(
            "Transferred",
            dictionary_table([
                LabeledValue::new("Received (RX)", Quantity::size(received)),
                LabeledValue::new("Sent (TX)", Quantity::size(sent)),
            ]),
        )]
    }
}

impl MobileModemsGroup {
    pub(super) fn modem_data_rows<'view>(
        &'view self,
        modem: &'view Mobile,
    ) -> Vec<GroupIndicator<'view>> {
        let BearerTraffic::Counted { .. } = modem.traffic else {
            return Vec::new();
        };
        vec![
            ModemDataIndicator { modem }
                .indicator()
                .with_hover_card(Box::new(move |_| {
                    self.mobile_modems
                        .hover_card_with(ModemDataIndicator { modem }.hover_card())
                })),
        ]
    }
}

pub struct ModemDataRow<'model> {
    pub group: MobileModemNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for ModemDataRow<'model> {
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
