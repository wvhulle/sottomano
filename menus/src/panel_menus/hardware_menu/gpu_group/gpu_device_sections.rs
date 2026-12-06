use sottomano_surfaces::hover_cards::hover_card_body::Section;

use super::{GpuGroup, gpu_device_access::GpuDevice};

impl GpuGroup {
    pub(super) fn model_sections(&self, device: &GpuDevice) -> Vec<Section> {
        self.discovery
            .sections_described_by(|_| vec![Section::from(&device.model)])
    }
}
