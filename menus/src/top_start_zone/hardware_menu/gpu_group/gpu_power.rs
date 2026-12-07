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
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::cpu_memory_compute::pci_gpu_samples::{GpuPowerDraw, GpuPowerLimit};
use sottomano_toml_config::Config;
use uom::{
    fmt::DisplayStyle::Abbreviation,
    si::{f64::Power, power::watt},
};

use super::gpu_device_access::{GpuDevice, GpuDeviceAccess};
use crate::group_indicators::node_tree::{
    HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, PanelItem,
    PanelNode, PlacedReading,
};

fn watt_text(power: Power) -> String {
    format!("{:.0}", power.into_format_args(watt, Abbreviation))
}

pub fn gpu_power_hover_card(power: &GpuPowerDraw) -> Vec<Section> {
    vec![Section::new(
        "Usage",
        dictionary_table(
            [
                Some(LabeledValue::new(
                    "Draw",
                    Quantity::power(power.draw).decimals(0),
                )),
                match power.limit {
                    GpuPowerLimit::Enforced(limit) => Some(LabeledValue::new(
                        "Limit",
                        Quantity::power(limit).decimals(0),
                    )),
                    GpuPowerLimit::NotExposed => None,
                },
            ]
            .into_iter()
            .flatten(),
        ),
    )]
}

pub struct GpuPower {
    pub state: IndicatorState,
}

impl GpuPower {}

impl PanelNode for GpuPower {
    type Message = NodeStateMessage;
    type Input<'input> = PlacedReading<'input, GpuDevice>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, GpuDevice>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            device: &'node GpuDevice,
        ) -> Element<'node, NodeStateMessage> {
            device
                .snapshot_value()
                .unlisted_while_missing()
                .view(config, |_snapshot| match device.power_label() {
                    Some(power_label) => {
                        panel_text(&config.theme.font, watt_text(power_label.draw)).into()
                    }
                    None => Space::new().into(),
                })
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::Lightning(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(value_view(config, input.reading))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config))
                .value(value_view(config, input.reading))
                .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, input.reading),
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

impl HoverCarded for GpuPower {
    type CardInput<'input> = PlacedReading<'input, GpuDevice>;

    fn name(&self) -> NodeName {
        NodeName::fixed("GPU power")
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let device = input.reading;
        let sections = 'sections: {
            let GpuDeviceAccess::Readable { snapshot, .. } = &device.access else {
                break 'sections Vec::new();
            };
            match device.power_label() {
                Some(power_label) => snapshot.hover_card_with(gpu_power_hover_card(&power_label)),
                None => Vec::new(),
            }
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
