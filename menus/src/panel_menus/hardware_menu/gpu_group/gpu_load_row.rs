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
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::{
    SnapshotSource,
    cpu_memory_compute::pci_gpu_samples::{GpuSnapshot, PciBusId},
};

use super::{
    GpuDeviceNode, GpuGroup, GpuInteraction,
    gpu_device_access::{GpuDevice, GpuDeviceAccess},
};
use crate::group_indicators::{
    group_indicator::{GroupIndicator, IndicatorRefresh},
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    indicator_group_content::GroupEvent,
    panel_node::{Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    subscribed_snapshot::SubscribedSnapshot,
};

pub(super) const GPU_LOAD_GLYPH: Phosphor = Phosphor::GraphicsCard(Weight::Regular);

pub(crate) const GPU_SNAPSHOT_FALLBACK_GLYPH: IconGlyph =
    IconGlyph::Phosphor(Phosphor::GraphicsCard(Weight::Regular));

pub fn gpu_load_indicator(snapshot: &GpuSnapshot) -> GroupIndicator<'_> {
    let glyph = snapshot
        .vendor
        .vendor_logo()
        .map_or(GPU_SNAPSHOT_FALLBACK_GLYPH, IconGlyph::from);
    GroupIndicator::glyph_only(GpuSnapshot::NAME, glyph)
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Unlabeled,
            gauge: ReadoutGauge::Gauged {
                fill: snapshot.load,
                live: snapshot.load,
            },
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(move |_| gpu_load_hover_card(snapshot)))
}

pub fn gpu_load_hover_card(snapshot: &GpuSnapshot) -> Vec<Section> {
    vec![Section::new(
        "Load",
        dictionary_table([LabeledValue::new("GPU", Quantity::share(snapshot.load))]),
    )]
}

impl GpuGroup {
    pub(super) fn gpu_load_rows<'view>(
        &'view self,
        bus: &'view PciBusId,
        device: &'view GpuDevice,
    ) -> Vec<GroupIndicator<'view>> {
        match &device.access {
            GpuDeviceAccess::Readable { snapshot, .. } => snapshot
                .indicator_rows(
                    |held_snapshot| vec![gpu_load_indicator(held_snapshot)],
                    GPU_LOAD_GLYPH.into(),
                )
                .into_iter()
                .map(|load_row| self.wired_gpu_load_indicator(bus, device, snapshot, load_row))
                .collect(),
            GpuDeviceAccess::Unreadable { handle_failure } => vec![
                handle_failure
                    .indicator(GPU_LOAD_GLYPH.into())
                    .with_hover_card(Box::new(move |_| {
                        [handle_failure.source_state()]
                            .into_iter()
                            .chain(self.model_sections(device))
                            .collect()
                    }))
                    .refreshed_by(GpuInteraction::Refresh(bus.clone())),
            ],
        }
    }

    pub(super) fn wired_gpu_load_indicator<'view>(
        &'view self,
        bus: &'view PciBusId,
        device: &'view GpuDevice,
        snapshot: &'view SubscribedSnapshot<GpuSnapshot>,
        load_indicator: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        load_indicator
            .with_hover_card(Box::new(move |_| {
                snapshot
                    .sections_described_by(gpu_load_hover_card)
                    .into_iter()
                    .chain(self.model_sections(device))
                    .collect()
            }))
            .refreshed_by(GpuInteraction::Refresh(bus.clone()))
    }
}

pub struct GpuLoadRow<'model> {
    pub group: GpuDeviceNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for GpuLoadRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
