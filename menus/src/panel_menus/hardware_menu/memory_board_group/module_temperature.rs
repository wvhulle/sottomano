use sottomano_surfaces::{
    background_runtime::{background_work::first_delivery, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{hover_card_body::Section, value_cells::LabeledValue},
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::cpu_memory_compute::{
    memory_module_temperatures::MemoryModuleTemperatures, temperature_thresholds::celsius_text,
};
use sottomano_toml_config::Config;
use uom::si::f64::ThermodynamicTemperature;

use super::{MemoryBoardGroup, MemoryBoardInteraction, MemoryBoardMessage};
use crate::group_indicators::{
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
    panel_node::{Held, Indicator, PanelNode, Refresh},
};

#[derive(Clone)]
pub struct MemoryModuleTemperatureIndicator {
    pub bus_address: String,
    pub temperature: ThermodynamicTemperature,
}

impl MemoryModuleTemperatureIndicator {
    pub fn hover_card(&self) -> Vec<Section> {
        vec![Section::hardware_identity([LabeledValue::new(
            self.bus_address.clone(),
            Quantity::temperature(self.temperature),
        )])]
    }
}

pub struct ModuleTemperature<'model> {
    pub memory_board: &'model MemoryBoardGroup,
    pub module: MemoryModuleTemperatureIndicator,
}

impl<'model> PanelNode<'model> for ModuleTemperature<'model> {
    type Message = MemoryBoardMessage;
    type Interaction = MemoryBoardInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(format!("Module {}", self.module.bus_address).into())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::ThermometerSimple(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.memory_board
            .module_temperatures
            .hover_card_with(self.module.hover_card())
    }
}

impl<'model> Indicator<'model> for ModuleTemperature<'model> {
    type Reading = MemoryModuleTemperatures;

    fn reading(&self) -> Held<'model, MemoryModuleTemperatures> {
        Held::from(&self.memory_board.module_temperatures)
    }

    fn readout(
        &self,
        _temperatures: &'model MemoryModuleTemperatures,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(celsius_text(self.module.temperature)),
            ..IndicatorReadout::default()
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<MemoryBoardMessage, MemoryBoardInteraction> {
        Refresh::Fetch(
            first_delivery::<MemoryModuleTemperatures>(())
                .map(MemoryBoardMessage::ModuleTemperatures),
        )
    }
}

impl MemoryBoardGroup {
    pub(super) fn module_temperatures(&self) -> Vec<ModuleTemperature<'_>> {
        self.module_temperatures
            .get()
            .into_iter()
            .flat_map(|temperatures| {
                temperatures.modules.iter().map(|module| ModuleTemperature {
                    memory_board: self,
                    module: MemoryModuleTemperatureIndicator {
                        bus_address: module.bus_address.clone(),
                        temperature: module.temperature,
                    },
                })
            })
            .collect()
    }
}
