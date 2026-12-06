use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, hover_card_source_delivery::HoverCard},
        vendor_logo::VendorLogo,
    },
};
use sottomano_system_readings::host_machine_identity::udev_hardware_identity::{
    CpuModel, HardwareText,
};

use super::{ComputeGroup, ComputeGroupNode};
use crate::group_indicators::{
    group_indicator::{GroupIndicator, IndicatorRefresh, PanelVisibility},
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    indicator_group_content::GroupEvent,
    panel_node::{Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
};

pub(super) fn cpu_model_panel_visibility(model: &CpuModel) -> PanelVisibility {
    match model.identity.name {
        HardwareText::Reported(_) => PanelVisibility::Shown,
        HardwareText::Unreported => PanelVisibility::Hidden,
    }
}

pub(super) fn cpu_model_indicator(model: &CpuModel) -> GroupIndicator<'_> {
    let glyph = model.identity.vendor.vendor_logo().map_or_else(
        || Phosphor::IdentificationCard(Weight::Regular).into(),
        IconGlyph::from,
    );
    let label = match &model.architecture.microarchitecture {
        HardwareText::Reported(microarchitecture) => {
            ReadoutLabel::Labeled(microarchitecture.clone())
        }
        HardwareText::Unreported => ReadoutLabel::Unlabeled,
    };
    GroupIndicator::glyph_only("CPU model", glyph)
        .with_readout(IndicatorReadout {
            label,
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        })
        .with_panel_visibility(cpu_model_panel_visibility(model))
        .with_hover_card(Box::new(move |_| cpu_model_hover_card(model)))
}

pub(super) fn cpu_model_hover_card(model: &CpuModel) -> Vec<Section> {
    vec![Section::from(model)]
}

impl ComputeGroup {
    pub(super) fn cpu_model_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.host_hardware
            .get()
            .map(|hardware| cpu_model_indicator(&hardware.cpu))
            .into_iter()
            .flat_map(GroupIndicator::when_shown)
            .map(|model_row| model_row.with_hover_card(Box::new(move |_| self.cpu_model_card())))
            .collect()
    }

    fn cpu_model_card(&self) -> Vec<Section> {
        let Some(host_hardware) = self.host_hardware.get() else {
            return Vec::new();
        };
        let model = &host_hardware.cpu;
        if cpu_model_panel_visibility(model) != PanelVisibility::Shown {
            return Vec::new();
        }
        self.host_hardware
            .hover_card_with(cpu_model_hover_card(model))
    }
}

pub struct CpuModelRow<'model> {
    pub group: ComputeGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for CpuModelRow<'model> {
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
