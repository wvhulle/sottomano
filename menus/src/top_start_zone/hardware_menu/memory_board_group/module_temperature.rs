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
    hover_cards::{hover_card_body::{Section, dictionary_table}, value_cells::LabeledValue},
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::cpu_memory_compute::{
    memory_module_temperatures::{MemoryModuleTemperature, MemoryModuleTemperatures},
    temperature_thresholds::celsius_text,
};
use sottomano_toml_config::Config;

use super::MemoryBoardReadings;
use crate::group_indicators::node_tree::{
    HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, NodeValue,
    PanelItem, PanelNode, PlacedReading,
};

pub fn module_row_name(bus_address: &str) -> NodeName {
    NodeName::Named(format!("Module {bus_address}").into())
}

pub struct ModuleTemperature {
    pub bus_address: String,
    pub state: IndicatorState,
}

impl ModuleTemperature {
    fn reading<'node>(
        &self,
        temperatures: &'node MemoryModuleTemperatures,
    ) -> Option<&'node MemoryModuleTemperature> {
        temperatures
            .modules
            .iter()
            .find(|module| module.bus_address == self.bus_address)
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
    type Input<'input> = PlacedReading<'input, MemoryBoardReadings>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, MemoryBoardReadings>,
    ) -> Element<'node, NodeStateMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::ThermometerSimple(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.value_view(config, input.reading))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config))
                .value(self.value_view(config, input.reading))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.reading),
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

impl HoverCarded for ModuleTemperature {
    type CardInput<'input> = PlacedReading<'input, MemoryBoardReadings>;

    fn name(&self) -> NodeName {
        module_row_name(&self.bus_address)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = {
            let sections = match readings
                .module_temperatures
                .get()
                .and_then(|temperatures| self.reading(temperatures))
            {
                Some(module) => vec![Section::new(
                    "Hardware",
                    dictionary_table([LabeledValue::new(
                        self.bus_address.clone(),
                        Quantity::temperature(module.temperature),
                    )]),
                )],
                None => Vec::new(),
            };
            readings.module_temperatures.hover_card_with(sections)
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
