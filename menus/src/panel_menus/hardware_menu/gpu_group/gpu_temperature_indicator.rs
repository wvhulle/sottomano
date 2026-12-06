use maud::html;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    notification_toasts::ongoing_toast::SeverityToast,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::cpu_memory_compute::{
    pci_gpu_samples::{GpuTemperatureLimits, GpuTemperatureThreshold, PciBusId},
    temperature_thresholds::celsius_text,
};
use sottomano_toml_config::severity::{Crossing, Severity};
use uom::si::f64::ThermodynamicTemperature;

use super::{
    GpuGroup, GpuInteraction,
    gpu_device_access::{GpuDevice, GpuDeviceAccess},
};
use crate::group_indicators::{
    group_indicator::GroupIndicator,
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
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
        alert.also_from_menu_handle().with_state_toast(
            SeverityToast::new(Severity::Critical, "GPU overheating").with_body(html! { (label) }),
        )
    }

    pub fn indicator<'indicator>(self) -> GroupIndicator<'indicator> {
        GroupIndicator::glyph_only(
            GPU_TEMPERATURE_NAME,
            Phosphor::ThermometerSimple(Weight::Regular).into(),
        )
        .with_alert(self.alert())
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Labeled(celsius_text(self.current)),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(move |_| self.hover_card()))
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

impl GpuGroup {
    pub(super) fn gpu_temperature_rows<'view>(
        bus: &'view PciBusId,
        device: &'view GpuDevice,
    ) -> Vec<GroupIndicator<'view>> {
        let GpuDeviceAccess::Readable { snapshot, .. } = &device.access else {
            return Vec::new();
        };
        device
            .temperature_label()
            .map(|temperature_label| {
                temperature_label
                    .indicator()
                    .with_hover_card(Box::new(move |_| {
                        snapshot.hover_card_with(temperature_label.hover_card())
                    }))
                    .refreshed_by(GpuInteraction::Refresh(bus.clone()))
            })
            .into_iter()
            .collect()
    }
}
