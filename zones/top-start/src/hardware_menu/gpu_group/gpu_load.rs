use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    node_tree::{ChildState, IndicatorNode, SectionNode, panel_node::PanelNode},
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

pub struct GpuLoad {
    pub state: ChildState,
    pub sections: BTreeMap<GpuLoadSection, SectionNode<GpuLoad>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GpuLoadSection {
    Load,
    Hardware,
}

impl Default for GpuLoad {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    GpuLoadSection::Load,
                    SectionNode::<GpuLoad>::listed(
                        GpuSnapshotSource::NAME,
                        |_node, input, _config, _clock| {
                            input.device.snapshot_section(gpu_load_section)
                        },
                    ),
                ),
                (
                    GpuLoadSection::Hardware,
                    SectionNode::<GpuLoad>::listed("Hardware", |_node, input, _config, _clock| {
                        input
                            .discovery
                            .section(|_| SectionBody::from(&input.device.model))
                    }),
                ),
            ]),
        }
    }
}

impl Display for GpuLoad {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(GpuSnapshotSource::NAME)
    }
}

impl Index<GpuLoadSection> for GpuLoad {
    type Output = SectionNode<GpuLoad>;

    fn index(&self, section: GpuLoadSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for GpuLoad {
    type ChildKey = GpuLoadSection;
    type Child = SectionNode<GpuLoad>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = GpuInput<'parent>;
    type Message = GpuIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = GpuLoadSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<GpuCard> for GpuLoad {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        input: GpuInput<'node>,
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
