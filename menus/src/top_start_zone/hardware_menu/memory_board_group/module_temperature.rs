use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{hover_card_body::Section, value_cells::LabeledValue},
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::cpu_memory_compute::{
    memory_module_temperatures::{MemoryModuleTemperature, MemoryModuleTemperatures},
    temperature_thresholds::celsius_text,
};
use sottomano_toml_config::Config;

use super::{MemoryBoardReadings, MemoryRowInput};
use crate::group_indicators::node_tree::{
    IndicatorState, NodeAction, NodePlace, NodeStateMessage, NodeValue, PanelItem, PanelNode,
};

pub fn module_row_name(bus_address: &str) -> NodeName {
    NodeName::Named(format!("Module {bus_address}").into())
}

pub struct ModuleTemperature {
    pub bus_address: String,
    pub state: IndicatorState,
}

impl ModuleTemperature {
    pub fn name(&self) -> NodeName {
        module_row_name(&self.bus_address)
    }

    fn reading<'node>(
        &self,
        temperatures: &'node MemoryModuleTemperatures,
    ) -> Option<&'node MemoryModuleTemperature> {
        temperatures
            .modules
            .iter()
            .find(|module| module.bus_address == self.bus_address)
    }

    pub fn sections(&self, readings: &MemoryBoardReadings) -> Vec<Section> {
        let sections = match readings
            .module_temperatures
            .get()
            .and_then(|temperatures| self.reading(temperatures))
        {
            Some(module) => vec![Section::hardware_identity([LabeledValue::new(
                self.bus_address.clone(),
                Quantity::temperature(module.temperature),
            )])],
            None => Vec::new(),
        };
        readings.module_temperatures.hover_card_with(sections)
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, NodeStateMessage> {
        IconGlyph::from(Phosphor::ThermometerSimple(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        readings: &'node MemoryBoardReadings,
    ) -> Element<'node, NodeStateMessage> {
        NodeValue::from(&readings.module_temperatures).view(config, |temperatures| {
            match self.reading(temperatures) {
                Some(module) => {
                    panel_text(&config.theme.font, celsius_text(module.temperature)).into()
                }
                None => Space::new().into(),
            }
        })
    }
}

impl PanelNode for ModuleTemperature {
    type Message = NodeStateMessage;
    type Input<'input> = MemoryRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: MemoryRowInput<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(self.value_view(config, input.readings))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config))
                .value(self.value_view(config, input.readings))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.readings),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message).into()
    }
}
