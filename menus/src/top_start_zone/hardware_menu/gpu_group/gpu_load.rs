use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
        vendor_logo::VendorLogo,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, status_look::StatusLook},
};
use sottomano_system_readings::{SnapshotSource, cpu_memory_compute::pci_gpu_samples::GpuSnapshot};
use sottomano_toml_config::Config;

use super::gpu_device_access::{GpuDevice, GpuDeviceAccess};
use crate::group_indicators::{
    gauge::Gauge,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode,
    },
};

pub const GPU_SNAPSHOT_FALLBACK_GLYPH: IconGlyph =
    IconGlyph::Phosphor(Phosphor::GraphicsCard(Weight::Regular));

pub fn gpu_load_hover_card(snapshot: &GpuSnapshot) -> Vec<Section> {
    vec![Section::new(
        "Load",
        dictionary_table([LabeledValue::new("GPU", Quantity::share(snapshot.load))]),
    )]
}

pub fn gpu_icon_view<'node, Message: 'node>(
    device: &GpuDevice,
    config: &Config,
) -> Element<'node, Message> {
    device
        .latest_snapshot()
        .and_then(|snapshot| snapshot.vendor.vendor_logo())
        .map_or(GPU_SNAPSHOT_FALLBACK_GLYPH, IconGlyph::from)
        .view(config.theme.font.icon_size_px, text_color)
}

pub struct GpuLoad {
    pub state: IndicatorState,
}

impl GpuLoad {
    pub fn value_view<'node, Message: 'node>(
        config: &'node Config,
        device: &'node GpuDevice,
    ) -> Element<'node, Message> {
        device.snapshot_value().view(config, |snapshot| {
            Gauge::new(
                snapshot.load,
                StatusLook::default(),
                config.theme.font.icon_size_px,
                config.theme.line_widths.fill_gauges,
            )
            .into()
        })
    }
}

impl PanelNode for GpuLoad {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent GpuDevice;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| gpu_icon_view(from_parent, config))
                    .value(Self::value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(gpu_icon_view(from_parent, config))
                .value(Self::value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => Self::value_view(config, from_parent),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for GpuLoad {
    fn name(&self) -> NodeName {
        NodeName::fixed(GpuSnapshot::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let device = from_parent;
        let sections: Vec<Section> = {
            let model_sections = [Section::from(&device.model)];
            match &device.access {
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
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
