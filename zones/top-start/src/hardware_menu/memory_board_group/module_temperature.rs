use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, NodeValue,
    PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_figures},
};
use sottomano_system_readings::cpu_memory_compute::{
    memory_module_temperatures::{
        MemoryModuleTemperature, MemoryModuleTemperatures, MemoryModuleTemperaturesSource,
    },
    temperature_thresholds::celsius_text,
};
use sottomano_toml_config::Config;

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
        module_temperatures: &'node LatestSourceValue<MemoryModuleTemperaturesSource>,
    ) -> Element<'node, NodeStateMessage> {
        NodeValue::from(module_temperatures).view(config, |temperatures| {
            match self.reading(temperatures) {
                Some(module) => {
                    panel_figures(&config.theme.font, celsius_text(module.temperature)).into()
                }
                None => Space::new().into(),
            }
        })
    }
}

impl PanelNode for ModuleTemperature {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<MemoryModuleTemperaturesSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::ThermometerSimple(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
                .value(self.value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, from_parent),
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

impl CardedNode for ModuleTemperature {
    fn name(&self) -> NodeName {
        module_row_name(&self.bus_address)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let module_temperatures = from_parent;
        let sections =
            [
                module_temperatures.section(|temperatures| match self.reading(temperatures) {
                    Some(module) => SectionBody::from(dictionary_table([LabeledValue::new(
                        self.bus_address.clone(),
                        Quantity::temperature(module.temperature),
                    )])),
                    None => SectionBody {
                        caption: Caption::Uncaptioned,
                        content: SectionContent::Paragraph(
                            "this module reports no temperature".into(),
                        ),
                    },
                }),
            ];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
