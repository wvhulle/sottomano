use maud::html;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::AlertWatch},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    notification_toasts::ongoing_toast::SeverityToast,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::cpu_memory_compute::{
    pci_gpu_samples::{GpuTemperatureLimits, GpuTemperatureThreshold, PciBusId},
    temperature_thresholds::celsius_text,
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity},
};
use uom::si::f64::ThermodynamicTemperature;

use super::{GpuDevice, GpuInteraction, GpuMessage, gpu_device_access::GpuDeviceAccess};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode, Presence, Refresh},
    },
    panel_menus::hardware_menu::gpu_group::GpuSnapshot,
};

const GPU_TEMPERATURE_NAME: &str = "GPU temperature";

#[derive(Clone, Copy)]
pub struct GpuTemperatureLabel {
    pub current: ThermodynamicTemperature,
    pub limits: GpuTemperatureLimits,
}

impl GpuTemperatureLabel {
    #[must_use]
    pub fn alert(self) -> IndicatorAlert {
        let label = celsius_text(self.current);
        let celsius = |limit: &ThermodynamicTemperature| celsius_text(*limit);
        let alert = IndicatorAlert::new(GPU_TEMPERATURE_NAME, self.status_look());
        let alert = match self.limits.target_max {
            GpuTemperatureThreshold::Reported(target) => {
                alert.warning_past(Crossing::AtOrAbove, &target, celsius)
            }
            GpuTemperatureThreshold::NotExposed => alert,
        };
        let alert = match self.limits.slowdown {
            GpuTemperatureThreshold::Reported(slowdown) => {
                alert.critical_past(Crossing::AtOrAbove, &slowdown, celsius)
            }
            GpuTemperatureThreshold::NotExposed => alert,
        };
        alert.with_state_toast(
            SeverityToast::new(Severity::Critical, "GPU overheating").with_body(html! { (label) }),
        )
    }

    fn status_look(&self) -> StatusLook {
        let reached = |threshold: GpuTemperatureThreshold| matches!(threshold, GpuTemperatureThreshold::Reported(limit) if Crossing::AtOrAbove.past(&self.current, &limit));
        if reached(self.limits.slowdown) {
            StatusLook {
                severity: Severity::Critical,
                ..StatusLook::default()
            }
        } else if reached(self.limits.target_max) {
            StatusLook {
                severity: Severity::Warning,
                ..StatusLook::default()
            }
        } else {
            StatusLook::default()
        }
    }

    pub fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Now",
            dictionary_table([LabeledValue::new(
                "GPU",
                Quantity::temperature(self.current),
            )]),
        )]
    }
}

pub struct GpuTemperature<'model> {
    pub bus: &'model PciBusId,
    pub device: &'model GpuDevice,
}

impl<'model> PanelNode<'model> for GpuTemperature<'model> {
    type Message = GpuMessage;
    type Interaction = GpuInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(GPU_TEMPERATURE_NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::ThermometerSimple(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        let GpuDeviceAccess::Readable { snapshot, .. } = &self.device.access else {
            return Vec::new();
        };
        self.device
            .temperature_label()
            .map(|temperature_label| snapshot.hover_card_with(temperature_label.hover_card()))
            .unwrap_or_default()
    }
}

impl<'model> Indicator<'model> for GpuTemperature<'model> {
    type Reading = GpuSnapshot;

    fn default_watch(&self) -> AlertWatch {
        AlertWatch::Watched
    }

    fn reading(&self) -> Held<'model, GpuSnapshot> {
        self.device.held_snapshot().unlisted_while_absent()
    }

    fn listed(&self, _snapshot: &'model GpuSnapshot) -> Presence {
        match self.device.temperature_label() {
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
            label: match self.device.temperature_label() {
                Some(temperature_label) => {
                    ReadoutLabel::Labeled(celsius_text(temperature_label.current))
                }
                None => ReadoutLabel::Unlabeled,
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        _snapshot: &'model GpuSnapshot,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        match self.device.temperature_label() {
            Some(temperature_label) => temperature_label.alert(),
            None => IndicatorAlert::new(GPU_TEMPERATURE_NAME, StatusLook::default()),
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<GpuMessage, GpuInteraction> {
        Refresh::Interaction(GpuInteraction::Refresh(self.bus.clone()))
    }
}
