use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    node_tree::{IndexedIndicator, IndicatorNode, IndicatorState, PressStates, SectionNode},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
        vendor_logo::VendorLogo,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::pci_gpu_samples::{GpuSnapshot, GpuSnapshotSource},
};
use sottomano_toml_config::Config;

use super::gpu_card::{GpuCard, GpuIndicatorMessage, GpuInput};

pub const GPU_SNAPSHOT_FALLBACK_GLYPH: IconGlyph =
    IconGlyph::Phosphor(Phosphor::GraphicsCard(Weight::Regular));

pub fn gpu_load_section(snapshot: &GpuSnapshot) -> SectionBody {
    SectionBody::from(dictionary_table([LabeledValue::new(
        "GPU",
        Quantity::share(snapshot.load),
    )]))
}

pub struct GpuLoad;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GpuLoadSection {
    Load,
    Hardware,
}

pub fn gpu_load_indicator() -> IndexedIndicator<GpuLoad, GpuLoadSection, (), GpuCard> {
    IndexedIndicator {
        node: GpuLoad,
        sections: BTreeMap::from([
            (
                GpuLoadSection::Load,
                SectionNode::<GpuLoad, GpuCard>::listed(
                    GpuSnapshotSource::NAME,
                    |_node, input, _config, _clock| input.device.snapshot_section(gpu_load_section),
                ),
            ),
            (
                GpuLoadSection::Hardware,
                SectionNode::<GpuLoad, GpuCard>::listed(
                    "Hardware",
                    |_node, input, _config, _clock| {
                        input
                            .discovery
                            .section(|_| SectionBody::from(&input.device.model))
                    },
                ),
            ),
        ]),
        press_states: PressStates::default(),
    }
}

impl Display for GpuLoad {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(GpuSnapshotSource::NAME)
    }
}

impl IndicatorNode<GpuCard> for GpuLoad {
    fn icon<'node>(
        &'node self,
        input: GpuInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, GpuIndicatorMessage> {
        input
            .device
            .latest_snapshot()
            .map_or(GPU_SNAPSHOT_FALLBACK_GLYPH, |snapshot| {
                snapshot
                    .vendor
                    .vendor_logo()
                    .glyph_or(GPU_SNAPSHOT_FALLBACK_GLYPH)
            })
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: GpuInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, GpuIndicatorMessage> {
        ControlledValue::Uncontrolled(input.device.snapshot_value().view(config, |snapshot| {
            Gauge::new(
                snapshot.load,
                StatusLook::default(),
                config.theme.font.icon_size_px,
                config.theme.line_widths.fill_gauges,
            )
            .into()
        }))
    }
}
