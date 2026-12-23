use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
        vendor_logo::VendorLogo,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, status_look::StatusLook},
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::pci_gpu_samples::{GpuDiscoverySource, GpuSnapshot, GpuSnapshotSource},
};
use sottomano_toml_config::Config;

use super::gpu_device_access::GpuDevice;

pub const GPU_SNAPSHOT_FALLBACK_GLYPH: IconGlyph =
    IconGlyph::Phosphor(Phosphor::GraphicsCard(Weight::Regular));

pub fn gpu_load_section(snapshot: &GpuSnapshot) -> SectionBody {
    SectionBody::from(dictionary_table([LabeledValue::new(
        "GPU",
        Quantity::share(snapshot.load),
    )]))
}

pub fn gpu_icon_view<'node, Message: 'node>(
    device: &GpuDevice,
    config: &Config,
) -> Element<'node, Message> {
    device
        .latest_snapshot()
        .map_or(GPU_SNAPSHOT_FALLBACK_GLYPH, |snapshot| {
            snapshot
                .vendor
                .vendor_logo()
                .glyph_or(GPU_SNAPSHOT_FALLBACK_GLYPH)
        })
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

#[derive(Clone, Copy)]
pub struct GpuLoadFromParent<'parent> {
    pub device: &'parent GpuDevice,
    pub discovery: &'parent LatestSourceValue<GpuDiscoverySource>,
}

impl PanelNode for GpuLoad {
    type Message = NodeStateMessage;
    type FromParent<'parent> = GpuLoadFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        let device = from_parent.device;
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| gpu_icon_view(device, config))
                    .value(Self::value_view(config, device))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(gpu_icon_view(device, config))
                .value(Self::value_view(config, device))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => Self::value_view(config, device),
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
        NodeName::fixed(GpuSnapshotSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let device = from_parent.device;
        let load_section = device.snapshot_section(gpu_load_section);
        let sections = [
            load_section,
            from_parent
                .discovery
                .titled_section("Hardware", |_| SectionBody::from(&device.model)),
        ];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
