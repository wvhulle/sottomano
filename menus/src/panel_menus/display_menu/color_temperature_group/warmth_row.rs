use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
};
use sottomano_toml_config::Config;

use super::{ColorTemperatureBusRequest, ColorTemperatureGroup, ColorTemperatureInteraction};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        display_menu::color_temperature_group::ColorTemperatureGroupNode,
        menu_routing::PanelMenusMessage,
    },
};

impl ColorTemperatureGroup {
    pub(super) fn warmth_rows<'view>(
        &'view self,
        config: &'view Config,
    ) -> Vec<GroupIndicator<'view>> {
        if self.gamma.get().is_none() {
            return Vec::new();
        }
        vec![
            GroupIndicator::slider(&self.warmth, config, ColorTemperatureInteraction::Warmth)
                .with_hover_card(Box::new(move |_| {
                    self.gamma.hover_card_with(vec![Section::new(
                        "Setting",
                        dictionary_table([LabeledValue::new(
                            "Temperature",
                            self.warmth.readout_cell(),
                        )]),
                    )])
                }))
                .refreshed_by(ColorTemperatureInteraction::OnBuses(
                    ColorTemperatureBusRequest::Refresh,
                )),
        ]
    }
}

pub struct WarmthRow<'model> {
    pub group: ColorTemperatureGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for WarmthRow<'model> {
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
