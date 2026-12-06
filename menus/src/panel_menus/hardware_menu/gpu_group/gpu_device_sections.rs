use chrono::Locale;
use sottomano_surfaces::{background_runtime::clock::Clock, hover_cards::hover_card_body::Section};
use sottomano_system_readings::cpu_memory_compute::pci_gpu_samples::GpuRuntimePower;

use super::{GpuGroup, gpu_device_access::GpuDevice, gpu_group_identity};
use crate::group_indicators::panel_node::NodeAlerts;

impl GpuGroup {
    pub(super) fn model_sections(&self, device: &GpuDevice) -> Vec<Section> {
        self.discovery
            .sections_described_by(|_| vec![Section::from(&device.model)])
    }

    #[must_use]
    pub fn handle_alerts(&self, locale: Locale, clock: Clock) -> NodeAlerts {
        self.devices
            .iter()
            .filter(|(_, device)| device.runtime_power == GpuRuntimePower::Awake)
            .filter_map(|(bus, device)| {
                let temperature_label = device.temperature_label()?;
                Some(
                    temperature_label
                        .alert()
                        .node_alerts(gpu_group_identity(bus), locale, clock),
                )
            })
            .collect()
    }
}
