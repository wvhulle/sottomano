use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
        vendor_logo::VendorLogo,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::{
    SnapshotSource,
    cpu_memory_compute::pci_gpu_samples::{GpuSnapshot, PciBusId},
};
use sottomano_toml_config::Config;

use super::{GpuDevice, GpuGroup, GpuInteraction, GpuMessage, gpu_device_access::GpuDeviceAccess};
use crate::group_indicators::{
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutGauge},
    panel_node::{Held, Indicator, PanelNode, Refresh},
};

pub(crate) const GPU_SNAPSHOT_FALLBACK_GLYPH: IconGlyph =
    IconGlyph::Phosphor(Phosphor::GraphicsCard(Weight::Regular));

pub fn gpu_load_hover_card(snapshot: &GpuSnapshot) -> Vec<Section> {
    vec![Section::new(
        "Load",
        dictionary_table([LabeledValue::new("GPU", Quantity::share(snapshot.load))]),
    )]
}

pub struct GpuLoad<'model> {
    pub gpu: &'model GpuGroup,
    pub bus: &'model PciBusId,
    pub device: &'model GpuDevice,
}

impl<'model> PanelNode<'model> for GpuLoad<'model> {
    type Message = GpuMessage;
    type Interaction = GpuInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(GpuSnapshot::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(
            self.device
                .latest_snapshot()
                .and_then(|snapshot| snapshot.vendor.vendor_logo())
                .map_or(GPU_SNAPSHOT_FALLBACK_GLYPH, IconGlyph::from),
        )
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        let model_sections = self.gpu.model_sections(self.device);
        match &self.device.access {
            GpuDeviceAccess::Readable { snapshot, .. } => snapshot
                .sections_described_by(gpu_load_hover_card)
                .into_iter()
                .chain(model_sections)
                .collect(),
            GpuDeviceAccess::Unreadable { handle_failure } => [handle_failure.source_state()]
                .into_iter()
                .chain(model_sections)
                .collect(),
        }
    }
}

impl<'model> Indicator<'model> for GpuLoad<'model> {
    type Reading = GpuSnapshot;

    fn reading(&self) -> Held<'model, GpuSnapshot> {
        self.device.held_snapshot()
    }

    fn readout(
        &self,
        snapshot: &'model GpuSnapshot,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            gauge: ReadoutGauge::Gauged {
                fill: snapshot.load,
                live: snapshot.load,
            },
            ..IndicatorReadout::default()
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<GpuMessage, GpuInteraction> {
        Refresh::Interaction(GpuInteraction::Refresh(self.bus.clone()))
    }
}
