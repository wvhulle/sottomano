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

use super::gpu_device_access::{GpuDevice, GpuDeviceAccess, GpuRowInput};
use crate::group_indicators::node_tree::{
    IndicatorState, NodeAction, NodePlace, NodeStateMessage, PanelItem, PanelNode, Presence,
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

impl GpuPower {
    pub fn name(&self) -> NodeName {
        NodeName::fixed("GPU power")
    }

    pub fn presence(&self, device: &GpuDevice) -> Presence {
        match device.power_label() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    pub fn sections(&self, device: &GpuDevice) -> Vec<Section> {
        let GpuDeviceAccess::Readable { snapshot, .. } = &device.access else {
            return Vec::new();
        };
        match device.power_label() {
            Some(power_label) => snapshot.hover_card_with(gpu_power_hover_card(&power_label)),
            None => Vec::new(),
        }
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, NodeStateMessage> {
        IconGlyph::from(Phosphor::Lightning(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value_view<'node>(
        &self,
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
}

impl PanelNode for GpuPower {
    type Message = NodeStateMessage;
    type Input<'input> = GpuRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: GpuRowInput<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(self.value_view(config, input.device))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config))
                .value(self.value_view(config, input.device))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.device),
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
