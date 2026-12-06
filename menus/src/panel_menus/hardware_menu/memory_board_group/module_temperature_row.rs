use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::cpu_memory_compute::temperature_thresholds::celsius_text;
use uom::si::f64::ThermodynamicTemperature;

use super::{MemoryBoardGroup, MemoryBoardGroupNode, MemoryBoardInteraction, MemoryBoardSource};
use crate::group_indicators::{
    group_indicator::{GroupIndicator, IndicatorRefresh},
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    indicator_group_content::GroupEvent,
    panel_node::{Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
};

#[derive(Clone)]
pub struct MemoryModuleTemperatureIndicator {
    pub bus_address: String,
    pub temperature: ThermodynamicTemperature,
}

impl MemoryModuleTemperatureIndicator {
    pub fn indicator<'indicator>(self) -> GroupIndicator<'indicator> {
        GroupIndicator::glyph_only(
            format!("Module {}", self.bus_address),
            Phosphor::ThermometerSimple(Weight::Regular).into(),
        )
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Labeled(celsius_text(self.temperature)),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    pub fn hover_card(&self) -> Vec<Section> {
        vec![Section::hardware_identity([LabeledValue::new(
            self.bus_address.clone(),
            Quantity::temperature(self.temperature),
        )])]
    }
}

impl MemoryBoardGroup {
    pub(super) fn module_temperature_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.temperature_indicators().collect()
    }

    fn temperature_indicators(&self) -> impl Iterator<Item = GroupIndicator<'_>> {
        self.module_temperatures
            .get()
            .into_iter()
            .flat_map(move |temperatures| {
                temperatures.modules.iter().map(move |module| {
                    let temperature_indicator = MemoryModuleTemperatureIndicator {
                        bus_address: module.bus_address.clone(),
                        temperature: module.temperature,
                    };
                    temperature_indicator
                        .clone()
                        .indicator()
                        .with_hover_card(Box::new(move |_| {
                            self.module_temperatures
                                .hover_card_with(temperature_indicator.hover_card())
                        }))
                        .refreshed_by(MemoryBoardInteraction::Refresh(
                            MemoryBoardSource::ModuleTemperatures,
                        ))
                })
            })
    }
}

pub struct ModuleTemperatureRow<'model> {
    pub group: MemoryBoardGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for ModuleTemperatureRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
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
