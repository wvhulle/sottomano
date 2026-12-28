use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, NodeValue, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, Section, SectionBody, SectionContent, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::themed_text::panel_figures,
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::{
        memory_module_temperatures::{
            MemoryModuleTemperature, MemoryModuleTemperatures, MemoryModuleTemperaturesSource,
        },
        temperature_thresholds::celsius_text,
    },
};
use sottomano_toml_config::Config;

use super::{MemoryBoardGroup, MemoryIndicatorMessage, MemoryInput};

pub struct ModuleTemperature {
    pub state: ChildState,
    pub bus_address: String,
    pub sections: BTreeMap<ModuleTemperatureSection, SectionNode<ModuleTemperature>>,
}

impl ModuleTemperature {
    pub(crate) fn listed_sections()
    -> BTreeMap<ModuleTemperatureSection, SectionNode<ModuleTemperature>> {
        BTreeMap::from([(
            ModuleTemperatureSection::Temperature,
            SectionNode::<ModuleTemperature>::listed(
                MemoryModuleTemperaturesSource::NAME,
                ModuleTemperature::temperature_section,
            ),
        )])
    }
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

    fn temperature_section(
        &self,
        input: MemoryInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> Section {
        input
            .module_temperatures
            .section(|temperatures| match self.reading(temperatures) {
                Some(module) => SectionBody::from(dictionary_table([LabeledValue::new(
                    self.bus_address.clone(),
                    Quantity::temperature(module.temperature),
                )])),
                None => SectionBody {
                    caption: Caption::Uncaptioned,
                    content: SectionContent::Paragraph("this module reports no temperature".into()),
                },
            })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModuleTemperatureSection {
    Temperature,
}

impl ModuleTemperature {
    #[must_use]
    pub fn new(bus_address: String) -> Self {
        Self {
            state: ChildState::default(),
            bus_address,
            sections: Self::listed_sections(),
        }
    }
}

impl Display for ModuleTemperature {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "Module {}", self.bus_address)
    }
}

impl Index<ModuleTemperatureSection> for ModuleTemperature {
    type Output = SectionNode<ModuleTemperature>;

    fn index(&self, section: ModuleTemperatureSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ModuleTemperature {
    type ChildKey = ModuleTemperatureSection;
    type Child = SectionNode<ModuleTemperature>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = MemoryInput<'parent>;
    type Message = MemoryIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = ModuleTemperatureSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<MemoryBoardGroup> for ModuleTemperature {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        _input: MemoryInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, MemoryIndicatorMessage> {
        IconGlyph::from(Phosphor::ThermometerSimple(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: MemoryInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, MemoryIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(input.module_temperatures).view(
            config,
            |temperatures| match self.reading(temperatures) {
                Some(module) => {
                    panel_figures(&config.theme.font, celsius_text(module.temperature)).into()
                }
                None => Space::new().into(),
            },
        ))
    }
}
