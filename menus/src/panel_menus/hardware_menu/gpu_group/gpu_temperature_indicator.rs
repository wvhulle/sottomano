use maud::html;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    notification_toasts::ongoing_toast::SeverityToast,
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_readings::cpu_memory_compute::{
    pci_gpu_samples::{GpuTemperatureLimits, GpuTemperatureThreshold, PciBusId},
    temperature_thresholds::celsius_text,
};
use sottomano_toml_config::severity::Severity;
use uom::si::f64::ThermodynamicTemperature;

use super::{
    GpuGroup, GpuInteraction,
    gpu_device_access::{GpuDevice, GpuDeviceAccess},
};
use crate::group_indicators::{
    group_indicator::GroupIndicator,
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    indicator_group_content::IndicatorListing,
};

#[derive(Clone, Copy)]
pub struct GpuTemperatureLabel {
    pub current: ThermodynamicTemperature,
    pub limits: GpuTemperatureLimits,
}

impl GpuTemperatureLabel {
    pub fn indicator<'indicator>(self) -> GroupIndicator<'indicator> {
        let label = celsius_text(self.current);
        let state = self.display_state();
        GroupIndicator::glyph_only(
            "GPU temperature",
            Phosphor::ThermometerSimple(Weight::Regular).into(),
            state,
        )
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Labeled(label.clone()),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        })
        .with_state_toast(
            SeverityToast::new(Severity::Critical, "GPU overheating").with_body(html! { (label) }),
        )
        .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    fn display_state(&self) -> IndicatorState {
        let reached = |threshold: GpuTemperatureThreshold| matches!(threshold, GpuTemperatureThreshold::Reported(limit) if self.current >= limit);
        if reached(self.limits.slowdown) {
            IndicatorState {
                activity: Activity::On,
                severity: Severity::Critical,
            }
        } else if reached(self.limits.target_max) {
            IndicatorState {
                activity: Activity::On,
                severity: Severity::Warning,
            }
        } else {
            IndicatorState {
                activity: Activity::On,
                severity: Severity::Normal,
            }
        }
    }

    pub fn hover_card(&self) -> Vec<Section> {
        let mut threshold_rows = Vec::new();
        if let GpuTemperatureThreshold::Reported(target) = self.limits.target_max {
            threshold_rows.push(LabeledValue::new(
                "Target maximum",
                Quantity::temperature(target),
            ));
        }
        if let GpuTemperatureThreshold::Reported(slowdown) = self.limits.slowdown {
            threshold_rows.push(LabeledValue::new(
                "Slows down at",
                Quantity::temperature(slowdown),
            ));
        }
        vec![
            Section::new(
                "Now",
                dictionary_table([LabeledValue::new(
                    "GPU",
                    Quantity::temperature(self.current),
                )]),
            ),
            Section::new("Thresholds", dictionary_table(threshold_rows)),
        ]
    }
}

impl GpuGroup {
    pub(super) fn gpu_temperature_listing<'view>(
        bus: &'view PciBusId,
        device: &'view GpuDevice,
    ) -> IndicatorListing<'view> {
        let GpuDeviceAccess::Readable { snapshot, .. } = &device.access else {
            return IndicatorListing::Listed(Vec::new());
        };
        IndicatorListing::Listed(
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
                .collect(),
        )
    }
}
