use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::cpu_memory_compute::pci_gpu_samples::{
    GpuPowerDraw, GpuPowerLimit, PciBusId,
};
use sottomano_toml_config::Config;
use uom::{
    fmt::DisplayStyle::Abbreviation,
    si::{f64::Power, power::watt},
};

use super::{GpuDevice, GpuInteraction, GpuMessage, gpu_device_access::GpuDeviceAccess};
use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode, Presence, Refresh},
    },
    panel_menus::hardware_menu::gpu_group::GpuSnapshot,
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

pub struct GpuPower<'model> {
    pub bus: &'model PciBusId,
    pub device: &'model GpuDevice,
}

impl<'model> PanelNode<'model> for GpuPower<'model> {
    type Message = GpuMessage;
    type Interaction = GpuInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("GPU power")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Lightning(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        let GpuDeviceAccess::Readable { snapshot, .. } = &self.device.access else {
            return Vec::new();
        };
        self.device
            .power_label()
            .map(|power_label| snapshot.hover_card_with(gpu_power_hover_card(&power_label)))
            .unwrap_or_default()
    }
}

impl<'model> Indicator<'model> for GpuPower<'model> {
    type Reading = GpuSnapshot;

    fn reading(&self) -> Held<'model, GpuSnapshot> {
        self.device.held_snapshot().unlisted_while_absent()
    }

    fn listed(&self, _snapshot: &'model GpuSnapshot) -> Presence {
        match self.device.power_label() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn readout(
        &self,
        _snapshot: &'model GpuSnapshot,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: match self.device.power_label() {
                Some(power_label) => ReadoutLabel::Labeled(watt_text(power_label.draw)),
                None => ReadoutLabel::Unlabeled,
            },
            ..IndicatorReadout::default()
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<GpuMessage, GpuInteraction> {
        Refresh::Interaction(GpuInteraction::Refresh(self.bus.clone()))
    }
}
